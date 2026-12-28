"""Row selection of tools/firmware/catalog_page.py, on synthetic inputs."""

import csv
import hashlib
import json
import sqlite3
import subprocess
import unittest
from pathlib import Path
from urllib.parse import unquote

import pytest

from tools.coldfire import fw
from tools.firmware import artifacts, catalog, catalog_page
from tools.patchkit.port_files import load_head
from tools.sharc_dev import sharc_catalog


def row(addr: int, score: float, anchors: str = "") -> dict[str, str]:
    return {"addr": hex(addr), "score": str(score), "anchors": anchors}


class PickRowsTest(unittest.TestCase):
    def test_labelled_first_then_score_skipping_anchored(self) -> None:
        members = {
            1: [
                row(0x10, 1.0),
                row(0x20, 5.0),
                row(0x30, 9.0, anchors="cf.x"),
                row(0x40, 3.0),
            ],
            2: [row(0x50, 2.0)],
        }
        picked = catalog_page.pick_rows(members, {0x10}, 3)
        self.assertEqual([r["addr"] for r in picked], ["0x10", "0x20", "0x40", "0x50"])

    def test_labelled_rows_are_kept_over_the_cap(self) -> None:
        members = {1: [row(0x10, 1.0), row(0x20, 2.0), row(0x30, 3.0)]}
        picked = catalog_page.pick_rows(members, {0x10, 0x20}, 1)
        self.assertEqual([r["addr"] for r in picked], ["0x20", "0x10"])


class SelectGroupsTest(unittest.TestCase):
    def test_small_groups_kept_only_when_labelled(self) -> None:
        groups = [
            {"id": "1", "size": "10"},
            {"id": "2", "size": "3"},
            {"id": "3", "size": "3"},
        ]
        keep, small = catalog_page.select_groups(groups, {3}, 10)
        self.assertEqual([g["id"] for g in keep], ["1", "3"])
        self.assertEqual(small, {3})


def inventory():
    rows = []
    for addr, group in ((0x10, 1), (0x20, 2), (0x30, -1)):
        rows.append(
            {
                **row(addr, 5.0, anchors="cf.existing" if addr == 0x30 else ""),
                "group": str(group),
                "name": 'Bitmap::<tag> & "quoted" </script>',
                "work_name": "",
                "class": "View",
                "anchor_grade": "1",
                "tags": "ui_helper,near:cf.param",
                "ui_callers": "2",
                "ui_strings": "3",
                "hint": "A\tB\nC",
                "pair_addr": "0x40",
                "pair_method": "strict",
                "pair_same_hash": "1",
                "rule_both": "0",
                "h_strict": "abcdef",
                "hash_count": "1",
                "stable": "",
                "rule_kind": "cf_func",
                "rule_ordinal": "",
                "caller_classes": "View:2",
                "callees_known": "draw",
                "size": "24",
            }
        )
    groups = [
        {
            "id": str(gid),
            "size": str(size),
            "grade": "1",
            "anchored": "0",
            "top_classes": "View",
            "top_strings": "UI",
            "top_tags": "ui_helper",
        }
        for gid, size in ((1, 10), (2, 1))
    ]
    glabels = {1: [{"label": "Views", "sdk_relevance": "UI", "summary": "Drawing"}]}
    labels = {
        0x10: [
            {
                "role": "Draw",
                "sdk_use": "yes",
                "evidence": "A\tB\nC",
                "proposed_anchor": "cf.draw",
            }
        ]
    }
    return rows, groups, glabels, labels


def payload(full=True, cpu="cf"):
    rows, groups, glabels, labels = inventory()
    if cpu == "sharc":
        for record in rows:
            record.update(
                role="master/fx",
                anchors="dsp.master.fn.q31_converter",
                hints="DO1",
                callers="2",
                callees="3",
                loops="1",
                do="1",
                prof_insns="80",
                candidate="0" if record["addr"] == "0x30" else "1",
            )
    return catalog_page.build_payload(
        "dt2-1.17",
        "dn2-1.12",
        rows,
        groups,
        [["0x10", "0x30", 2]],
        glabels,
        labels,
        10,
        1,
        full,
        cpu=cpu,
    )


@pytest.mark.parametrize("stamped", [False, True])
def test_group_labels_follow_members_when_groups_are_renumbered(tmp_path, stamped):
    src = tmp_path / "review-labels.jsonl"
    exact: dict[str, object] = {"group": 1, "label": "Exact"}
    changed: dict[str, object] = {"group": 2, "label": "Old membership"}
    if stamped:
        exact["members"] = ["0x10", "0x20"]
        changed["members"] = ["0x30", "0x50"]
    src.write_text(
        "\n".join(
            json.dumps(record)
            for record in (exact, changed, {"addr": "0x30", "role": "Address label"})
        )
    )
    rows = [
        {"group": "2", "addr": "0x10"},
        {"group": "2", "addr": "0x20"},
        {"group": "1", "addr": "0x30"},
        {"group": "1", "addr": "0x40"},
    ]
    previous = [
        {"group": "1", "addr": "0x10"},
        {"group": "1", "addr": "0x20"},
        {"group": "2", "addr": "0x30"},
        {"group": "2", "addr": "0x50"},
    ]
    groups, functions = catalog_page.read_labels(
        [str(src)],
        rows,
        None if stamped else previous,
    )
    assert {gid: labels[0]["label"] for gid, labels in groups.items()} == {2: "Exact"}
    assert functions[0x30][0]["role"] == "Address label"


def test_titles_show_observed_roles_and_class_names():
    group = {
        "id": "9",
        "size": "6",
        "top_classes": "voice:6",
        "top_strings": "unclassified/mixed | envelope or gain",
        "top_tags": "",
    }
    title, source = catalog_page.suggest_group_title(group, "sharc", [])
    assert title == "Voice · Envelope or gain"
    assert source == "Dominant DSP role and common decoder hint"
    group["top_classes"] = "ListView:4,KitManager:2"
    assert catalog_page.suggest_group_title(group, "cf", []) == (
        "ListView · KitManager",
        "Common classes",
    )


def test_full_inventory_keeps_small_anchored_and_ungrouped_rows():
    full = payload()
    assert {r["a"] for r in full["rows"]} == {"0x10", "0x20", "0x30"}
    assert {g["id"] for g in full["groups"]} == {1, 2, -1}
    assert full["total_groups"] == 3
    assert full["rows"][0]["nb"] == [["0x30", inventory()[0][2]["name"], True, 2]]
    assert [r["a"] for r in payload(False)["rows"]] == ["0x10"]


def test_review_tsv_roundtrips_evidence_labels_and_pair_links(tmp_path):
    rows, _, glabels, labels = inventory()
    path = tmp_path / "review.tsv"
    catalog_page.write_review_tsv(
        str(path), "dt2-1.17", "dn2-1.12", rows, glabels, labels
    )
    exported = catalog_page.read_tsv(str(path))
    assert len(exported) == 3
    assert exported[0]["hint"] == exported[0]["label_evidence"] == "A\tB\nC"
    assert exported[0]["label_sdk_use"] == "yes"
    assert exported[0]["group_label"] == "Views"
    assert exported[0]["review_link"] == "dt2-1.17-review.html#r-0x10"
    assert exported[0]["pair_review_link"] == "dn2-1.12-review.html#r-0x40"
    for key, value in rows[0].items():
        assert exported[0][key] == value


def test_custom_output_tsv_links_to_actual_html(tmp_path, monkeypatch):
    rows, groups, _, _ = inventory()
    atlas = tmp_path / "atlas"
    atlas.mkdir()
    monkeypatch.setattr(catalog_page, "ATLAS_DIR", str(atlas))
    monkeypatch.setattr(artifacts, "OUTPUT_ROOT", tmp_path)
    for suffix, records in (("-catalog.tsv", rows), ("-catalog-groups.tsv", groups)):
        with (atlas / ("dt2-1.17" + suffix)).open("w", newline="") as f:
            writer = csv.DictWriter(f, list(records[0]), delimiter="\t")
            writer.writeheader()
            writer.writerows(records)
    (atlas / "dt2-1.17-catalog-graph.json").write_text('{"edges": []}')
    output = tmp_path / "custom page.html"
    assert catalog_page.main(["dt2-1.17", "--out", str(output)]) == 0
    exported = catalog_page.read_tsv(str(output.with_suffix(".tsv")))
    for record in exported:
        filename, address = record["review_link"].split("#r-")
        assert filename == "custom%20page.html"
        assert output.parent / unquote(filename) == output
        assert (output.parent / unquote(filename)).is_file()
        assert address == record["addr"]


def test_sharc_review_reads_the_canonical_database(tmp_path, monkeypatch):
    atlas = tmp_path / "atlas"
    monkeypatch.setattr(catalog_page, "ATLAS_DIR", str(atlas))
    monkeypatch.setattr(artifacts, "OUTPUT_ROOT", tmp_path)
    image, other = next(iter(catalog_page.OTHER_IMAGE.items()))
    for current, addr, pair in ((image, 0x10, 0x40), (other, 0x40, 0x10)):
        path = artifacts.FirmwareArtifacts(current, "sharc").database
        path.parent.mkdir(parents=True)
        rows = [
            dict.fromkeys(column for column, _ in sharc_catalog.CATALOG_COLUMNS)
            for _ in range(2)
        ]
        for index, entry in enumerate(rows):
            entry.update(
                addr=addr + index,
                name="recovered_function",
                score=9,
                size=12,
                group=1,
                anchor_grade=1,
                tags="master_path",
            )
        rows[0].update(
            pair_addr=pair, role="master/fx", anchors="dsp.master.fn.q31_converter"
        )
        with sqlite3.connect(path) as db:
            dsp_hash = load_head(current, Path(catalog_page.ROOT))["port"]["dsp_sha256"]
            db.execute("CREATE TABLE meta (image TEXT, key TEXT, value TEXT)")
            db.executemany(
                "INSERT INTO meta VALUES (?,?,?)",
                [
                    (current, "image", current),
                    (current, "cpu", "sharc"),
                    (current, "image_sha256", dsp_hash),
                ],
            )
            db.execute(
                "CREATE TABLE functions (image TEXT, entry_sw INTEGER, end_sw INTEGER, name TEXT, label TEXT)"
            )
            db.executemany(
                "INSERT INTO functions VALUES (?,?,?,?,?)",
                [
                    (current, addr, addr + 1, "recovered_function", ""),
                    (current, addr + 1, addr + 2, "helper", ""),
                ],
            )
            catalog._write_table(db, "catalog", sharc_catalog.CATALOG_COLUMNS, rows)
            catalog._write_table(
                db,
                "catalog_groups",
                catalog.GROUP_COLUMNS,
                catalog.catalog_group_rows(rows, "role", "label"),
            )
            db.execute(
                "CREATE TABLE edges (image TEXT, from_function INTEGER, to_function INTEGER, kind TEXT)"
            )
            db.executemany(
                "INSERT INTO edges VALUES (?,?,?,?)",
                [
                    (current, addr, addr + 1, "call"),
                    (current, addr + 1, addr, "jump"),
                ],
            )
    for release in (image, other):
        assert fw.main(["review", "-i", release, "--core", "dsp"]) == 0
    current = artifacts.FirmwareArtifacts(image, "sharc")
    target = artifacts.FirmwareArtifacts(other, "sharc")
    output = current.review
    encoded_page = output.read_bytes()
    assert b'<meta charset="utf-8"' in encoded_page[:1024]
    page = encoded_page.decode("utf-8")
    assert "SHARC ·" in page
    data = json.loads(page.split("const DATA = ", 1)[1].split(";\n", 1)[0])
    assert data["cpu"] == "sharc" and data["full_inventory"]
    assert data["address_map_url"] == "review.addrmap.json"
    symbol_map = json.loads(output.with_suffix(".addrmap.json").read_text())
    assert symbol_map["review"] == {
        "cpu": "sharc",
        "file": output.name,
        "html_sha256": hashlib.sha256(encoded_page).hexdigest(),
        "entries": [0x10, 0x11],
    }
    assert symbol_map["entries"][0] == {
        "cpu": "sharc",
        "addr": 0x10,
        "size": 1,
        "name": "recovered_function",
        "layer": "fw",
    }
    assert data["rows"][0]["pair_url"] == f"../../{other}/dsp/review.html#r-0x40"
    assert data["rows"][0]["nb"] == [["0x11", "recovered_function", True, 2]]
    exported = catalog_page.read_tsv(str(current.review_tsv))
    assert len(exported) == 2
    for link_field, page_path in (
        ("review_link", output),
        ("pair_review_link", target.review),
    ):
        href, _ = exported[0][link_field].split("#r-")
        assert (current.review_tsv.parent / unquote(href)).resolve() == page_path
        assert page_path.is_file()
    with sqlite3.connect(current.database) as db:
        db.execute("UPDATE meta SET value='unknown' WHERE key='image_sha256'")
    assert fw.main(["review", "-i", image, "--core", "dsp"]) == 1
    assert output.read_bytes() == encoded_page


@pytest.mark.parametrize("with_peer", [False, True])
def test_review_json_obeys_recorded_catalog_pairing(
    tmp_path, monkeypatch, capsys, with_peer
):
    monkeypatch.setattr(artifacts, "OUTPUT_ROOT", tmp_path)
    image, other = next(iter(catalog_page.OTHER_IMAGE.items()))
    current = artifacts.FirmwareArtifacts(image, "sharc")
    peer = artifacts.FirmwareArtifacts(other, "sharc")
    # Both databases exist even for a standalone export.
    for target, address, counterpart in [(current, 0x10, 0x40), (peer, 0x40, 0x10)]:
        target.database.parent.mkdir(parents=True)
        rows, _, _, _ = inventory()
        row_data = (
            dict.fromkeys(column for column, _ in sharc_catalog.CATALOG_COLUMNS)
            | rows[0]
            | {
                "addr": address,
                "pair_addr": counterpart if with_peer else None,
            }
        )
        with sqlite3.connect(target.database) as db:
            catalog._write_table(
                db, "catalog", sharc_catalog.CATALOG_COLUMNS, [row_data]
            )
            db.execute(
                "CREATE TABLE function_index_meta (key TEXT PRIMARY KEY, value TEXT)"
            )
            db.execute(
                "INSERT INTO function_index_meta VALUES ('pair_image', ?)",
                ((other if target == current else image) if with_peer else "",),
            )
            db.execute(
                "CREATE TABLE edges (image TEXT, from_function INTEGER, to_function INTEGER, kind TEXT)"
            )
            db.execute(
                "CREATE TABLE catalog_groups (size INTEGER, id INTEGER, best INTEGER)"
            )

    assert fw.main(["review", "-i", image, "--core", "dsp", "--format", "json"]) == 0
    (record,) = json.loads(capsys.readouterr().out)["reviews"]
    assert record["release"] == image
    assert record["cpu"] == "sharc" and record["core"] == "dsp"
    assert record["peer"] == (other if with_peer else None)
    assert Path(record["database"]) == current.database
    assert Path(record["html"]) == current.review and current.review.is_file()
    exported = catalog_page.read_tsv(record["tsv"])
    assert exported[0]["review_link"] == "../review.html#r-0x10"
    assert bool(exported[0]["pair_review_link"]) == with_peer


def test_syx_review_rejects_unregistered_firmware(tmp_path, monkeypatch, capsys):
    monkeypatch.setattr(artifacts, "OUTPUT_ROOT", tmp_path / "out")
    stock = tmp_path / "Digitakt_II_OS1.17.syx"
    stock.write_bytes(b"unregistered")
    assert fw.main(["review", "--syx", str(stock), "--core", "dsp"]) == 1
    result = capsys.readouterr()
    assert "No device file matches" in result.err
    assert not result.out and not (tmp_path / "out").exists()


@pytest.mark.parametrize("target", ["source", "peer_tsv"])
def test_syx_review_checks_output_collisions_before_build(
    tmp_path, monkeypatch, capsys, target
):
    from tools.firmware import review_source

    monkeypatch.setattr(review_source, "ROOT", str(tmp_path))
    monkeypatch.setattr(artifacts, "OUTPUT_ROOT", tmp_path / "out")
    image, other = next(iter(catalog_page.OTHER_IMAGE.items()))
    primary = tmp_path / "primary"
    secondary = tmp_path / "other"
    primary.write_bytes(b"primary input")
    secondary.write_bytes(b"peer input")
    monkeypatch.setattr(
        review_source,
        "sharc_image",
        lambda path, _cpu: image if path == primary else other,
    )
    output = (
        primary
        if target == "source"
        else artifacts.FirmwareArtifacts(other, "sharc").review_tsv
    )

    assert (
        fw.main(
            [
                "review",
                "--syx",
                str(primary),
                "--other-syx",
                str(secondary),
                "--out",
                str(output),
            ]
        )
        == 1
    )
    assert "overlaps" in capsys.readouterr().err
    assert primary.read_bytes() == b"primary input"
    assert not (tmp_path / "out").exists()


def test_pair_outside_inventory_retains_evidence_without_dead_link(tmp_path):
    rows, groups, glabels, labels = inventory()
    data = catalog_page.build_payload(
        "dt2-1.17", "dn2-1.12", rows, groups, [], glabels, labels, 10, 20, True, {0x50}
    )
    assert data["rows"][0]["pair"] == "0x40"
    assert data["rows"][0]["pm"] == "strict"
    assert data["rows"][0]["pair_url"] == ""
    path = tmp_path / "review.tsv"
    catalog_page.write_review_tsv(
        str(path), "dt2-1.17", "dn2-1.12", rows, glabels, labels, {0x50}
    )
    assert catalog_page.read_tsv(str(path))[0]["pair_review_link"] == ""


def test_render_keeps_the_sharc_blocks_for_sharc_pages_only():
    template = (
        "a\n  <!-- sharc:begin -->\n  <b/>\n  <!-- sharc:end -->\n"
        "c\n  // sharc:begin\n  d();\n  // sharc:end\ne\n"
    )
    assert catalog_page.render(template, {"cpu": "cf"}, "") == "a\nc\ne\n"
    assert catalog_page.render(template, {"cpu": "sharc"}, "") == (
        "a\n  <b/>\nc\n  d();\ne\n"
    )


def test_render_escapes_html_without_changing_payload():
    data = payload()
    page = catalog_page.render(
        "<div>__SUBTITLE__</div><script>const DATA = __DATA__;</script>",
        data,
        '<img src=x onerror="x">',
    )
    assert "<img src=x" not in page
    assert page.count("</script>") == 1
    embedded = page.split("const DATA = ", 1)[1].removesuffix(";</script>")
    assert json.loads(embedded) == data
    assert (
        catalog_page.review_link('../x"<', '0x10"')
        == "..%2Fx%22%3C-review.html#r-0x10%22"
    )


@pytest.mark.parametrize(
    ("full", "cpu"), [(False, "cf"), (True, "cf"), (True, "sharc")]
)
def test_page_deep_links_local_triage_and_export(tmp_path, full, cpu):
    template = Path(catalog_page.TEMPLATE).read_text()
    page = catalog_page.render(template, payload(full, cpu), "Review")
    script = page.split("<script>", 1)[1].split("</script>", 1)[0]
    path = tmp_path / "page.js"
    path.write_text(script)
    # Run the generated script against a small DOM double: only the active group
    # should render, a hidden deep link must reveal its row, and local decisions
    # must survive a new page instance and be exportable/importable.
    harness = r"""
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const source = fs.readFileSync(process.argv[1], 'utf8');
const dsp = process.argv[2] === 'sharc';
const review = 'dt2-1.17' + (dsp ? '-dsp' : '');
class Element {
  constructor(tag) { this.tag = tag; this.nodeType = 1; this.children = []; this.events = {}; this.value = ''; this.classList = {add(){}, remove(){}}; }
  setAttribute(k,v) { this[k] = v; }
  append(...kids) { this.children.push(...kids); }
  replaceChildren(...kids) { this.children = kids; }
  addEventListener(k,v) { this.events[k] = v; }
  scrollIntoView() {}
  click() {}
  get lastChild() { return this.children.at(-1); }
}
const storage = new Map();
storage.set('digikit-catalog-decisions-' + review, JSON.stringify({
  [review + '-0x20']: {image:'dt2-1.17', ...(dsp ? {cpu:'sharc'} : {}), addr:'0x20',status:'later',anchor:'cf.hidden',note:'outside current selection'},
}));
let exported;
function boot(claude) {
  const ids = ['q','f-lab','f-open','f-grade','f-rel','groups','detail','progress','foot','banner','export','import','storage-mode','cf-discovery','find-bitmaps','find-params','f-cand','f-cand-label','hidden-hits'];
  const roots = Object.fromEntries(ids.map(id => [id,new Element('root')]));
  roots['f-lab'].checked = true;
  roots.import.disabled = true;
  function find(node,id) { return node.id === id ? node : node.children.map(c => find(c,id)).find(Boolean); }
  const context = vm.createContext({
    document: {createElement: t => new Element(t), createTextNode: t => ({nodeType:3,text:t,children:[]}), getElementById: id => roots[id] || Object.values(roots).map(r=>find(r,id)).find(Boolean)},
    window: {claude,addEventListener(){}}, location: {hash:'#r-0x30'}, history: {replaceState(){}},
    localStorage: {getItem:k=>storage.get(k),setItem:(k,v)=>storage.set(k,v)},
    matchMedia:()=>({matches:true}), setTimeout:()=>{}, Blob,
    URL: {createObjectURL:b=>{exported=b;return 'blob:test';},revokeObjectURL(){}},
  });
  vm.runInContext(source,context);
  return {context,roots};
}
(async()=> {
  let {context,roots} = boot();
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(vm.runInContext('state.group',context),-1);
  assert.equal(roots.detail.children[1].children.length,1);
  assert.equal(vm.runInContext('state.canWrite && state.local',context),true);
  const article = roots.detail.children[1].children[0];
  function all(node) { return [node,...node.children.flatMap(all)]; }
  assert(all(article).some(n=>n.href==='dn2-1.12' + (dsp ? '-dsp' : '') + '-review.html#r-0x40'));
  if (dsp) {
    assert.equal(roots['cf-discovery'].hidden,true);
    assert(all(article).some(n=>n.textContent?.includes('24 instructions')));
    assert(all(article).some(n=>n.textContent?.includes('80 executed instructions')));
    roots.q.value = 'q31 converter';
    roots.q.events.input();
    assert.equal(roots.detail.children[1].children.length,1);
    roots.q.value = '';
    roots.q.events.input();
    // The deep link to 0x30, no candidate, turned the filter off. With the filter on, a search says what it hides.
    assert.equal(roots['f-cand-label'].hidden,false);
    assert.equal(roots['f-cand'].checked,false);
    roots['f-cand'].checked = true;
    roots['f-cand'].events.input();
    assert.equal(roots['hidden-hits'].hidden,true);
    assert(all(roots.progress).some(n=>n.text?.includes('2 candidates')));
    roots.q.value = '0x30';
    roots.q.events.input();
    assert.equal(vm.runInContext('state.group',context),null);
    assert.equal(roots['hidden-hits'].hidden,false);
    assert(all(roots['hidden-hits']).some(n=>n.textContent?.startsWith('1 match is hidden')));
    all(roots['hidden-hits']).find(n=>n.id==='show-all').events.click();
    assert.equal(roots['f-cand'].checked,false);
    assert.equal(roots['hidden-hits'].hidden,true);
    assert.equal(vm.runInContext('state.group',context),-1);
    roots.q.value = '';
    roots.q.events.input();
    // A link to a group without candidates turns the filter off; one to a group with them leaves it on.
    roots['f-cand'].checked = true;
    vm.runInContext("location.hash='#g2'; followHash()",context);
    assert.equal(roots['f-cand'].checked,true);
    assert.equal(vm.runInContext('state.group',context),2);
    vm.runInContext("location.hash='#g-1'; followHash()",context);
    assert.equal(roots['f-cand'].checked,false);
    assert.equal(vm.runInContext('state.group',context),-1);
  }
  assert(all(article).some(n=>n.href==='#r-0x30'));
  assert(all(roots.detail).some(n=>n.textContent==='Ungrouped functions'));
  roots.q.value = 'views';
  roots.q.events.input();
  assert.equal(vm.runInContext('state.group',context),1);
  roots.q.value = '';
  roots.q.events.input();
  vm.runInContext("$('f-rel').value='UI'; jump('0x30')",context);
  assert.equal(vm.runInContext('state.group',context),-1);
  assert.equal(roots['f-rel'].value,'');
  await vm.runInContext("save(rowByAddr.get('0x30'),'keep','cf.test','local note',{})",context);
  assert(storage.size===1);
  ({context,roots}=boot());
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(vm.runInContext("statusOf('0x30')",context),'keep');
  roots.export.events.click();
  const records = (await exported.text()).trim().split('\n').map(line=>JSON.parse(line));
  assert.equal(records.find(d=>d.addr==='0x20').note,'outside current selection');
  const decision = records.find(d=>d.addr==='0x30');
  assert.equal(decision.note,'local note');
  decision.status='later';
  await roots.import.events.change({target:{files:[{text:async()=>JSON.stringify(decision)}],value:''}});
  assert.equal(vm.runInContext("statusOf('0x30')",context),'later');
  if (dsp) { assert.equal(decision.cpu,'sharc'); return; }
  let written;
  const db = {
    collection:()=>({limit:()=>({onSnapshot:fn=>fn({docs:[]})})}),
    doc:()=>({set:async body=>{written=body;},delete:async()=>{}}),
  };
  ({context,roots}=boot({use:async kind=>kind==='db'?db:{can:async()=>true}}));
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(vm.runInContext('state.local',context),false);
  assert.equal(roots.import.disabled,true);
  await vm.runInContext("save(rowByAddr.get('0x10'),'keep','cf.db','database note',{})",context);
  assert.equal(written.note,'database note');
  assert.equal(written.image,'dt2-1.17');
  ({context,roots}=boot({use:async kind=>kind==='db'?db:{can:async()=>false}}));
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(vm.runInContext('state.canWrite',context),false);
})().catch(e=>{console.error(e);process.exitCode=1;});
"""
    subprocess.run(
        ["node", "-e", harness, str(path), cpu],
        check=True,
        capture_output=True,
        text=True,
    )


if __name__ == "__main__":
    unittest.main()


@pytest.mark.parametrize("row, kept", [({}, False), ({"obs": []}, True)])
def test_the_page_holds_observation_code_only_with_observations(
    row: dict, kept: bool
) -> None:
    template = "a\n// observed:begin\nextra\n// observed:end\nb __SUBTITLE__ __DATA__"
    page = catalog_page.render(template, {"rows": [row]}, "s")
    assert ("extra\n" in page) is kept and "observed:" not in page
