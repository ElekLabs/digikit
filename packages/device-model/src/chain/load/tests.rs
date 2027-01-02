use super::*;
use crate::chain::CostShare;
use std::path::Path;

/// The one check that the data and the model agree: every `devices/*-chain.toml` loads and builds.
#[test]
fn every_chain_file_builds() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../devices");
    let mut found = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if !path.to_string_lossy().ends_with("-chain.toml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let name = path.display();
        let chain = ChainData::from_chain_toml(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let chain = chain.chain().unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(
            chain.slots().limit(Route::Send) <= chain.slots().total(),
            "{name}"
        );
        found += 1;
    }
    assert_eq!(found, 3, "the three devices with a chain");
}

#[test]
fn a_chain_file_without_a_table_is_refused() {
    assert!(matches!(
        ChainData::from_chain_toml("[device]\nshort = \"x\"\n"),
        Err(LoadError::NoChain)
    ));
}

#[test]
fn an_unknown_word_is_refused() {
    let text = "[chain]\nframes = 32\n[chain.slots]\ntotal = 0\nsend = 0\n[[chain.bus]]\nid = \"a\"\nformat = \"q99\"\nlayout = \"lanes\"\nchannels = 1\n";
    assert!(matches!(
        ChainData::from_chain_toml(text),
        Err(LoadError::Word {
            what: "bus format",
            ..
        })
    ));
}

fn chain_with_cost_groups(groups: &str) -> String {
    format!(
        "[chain]\nframes = 32\n[chain.slots]\ntotal = 0\nsend = 0\n[[chain.bus]]\nid = \"b\"\nformat = \"f32\"\nlayout = \"planar\"\nchannels = 2\n\
         [[chain.stage]]\nid = \"s\"\ncpu = \"sharc\"\nwrites = \"b\"\n{groups}"
    )
}

#[test]
fn a_function_in_two_cost_groups_of_the_file_is_refused() {
    let text = chain_with_cost_groups(
        "[[chain.stage.cost_group]]\nid = \"a\"\nfns = [\"x\"]\noutside = \"o\"\n[[chain.stage.cost_group]]\nid = \"b\"\nfns = [\"x\"]\noutside = \"o\"\n",
    );
    assert!(matches!(
        ChainData::from_chain_toml(&text),
        Err(LoadError::CostGroups(_))
    ));
}

#[test]
fn a_cost_only_stage_is_not_in_the_chain_but_its_cost_groups_are_read() {
    let text = chain_with_cost_groups(
        "[[chain.stage.cost_group]]\nid = \"a\"\nfns = [\"x\"]\noutside = \"o\"\n[[chain.stage]]\nid = \"shared\"\ncpu = \"sharc\"\ncost_only = true\n[[chain.stage.cost_group]]\nid = \"maths\"\nfns = [\"y\"]\noutside = \"o\"\n",
    );
    let data = ChainData::from_chain_toml(&text).unwrap();
    assert_eq!(data.chain().unwrap().stages().len(), 1);
    let groups = data.cost_groups();
    assert_eq!(
        groups
            .iter()
            .map(|p| (p.stage(), p.id()))
            .collect::<Vec<_>>(),
        [("s", "a"), ("shared", "maths")]
    );
}

#[test]
fn a_cost_group_names_its_nodes_or_says_why_it_has_none() {
    let group = |keys: &str| {
        let text = format!(
            "{}[[topology.node]]\nid = \"send.delay\"\nname = \"Delay\"\nkind = \"delay\"\nevidence = \"e\"\n",
            chain_with_cost_groups(&format!(
                "[[chain.stage.cost_group]]\nid = \"a\"\nfns = [\"x\"]\n{keys}"
            ))
        );
        ChainData::from_chain_toml(&text)
    };
    let named = group("nodes = [\"send.delay\"]\n").unwrap();
    assert_eq!(
        named.cost_shares(),
        [CostShare::Nodes(&["send.delay".to_string()][..])]
    );
    assert_eq!(
        group("outside = \"copy\"\n").unwrap().cost_shares(),
        [CostShare::Outside("copy")]
    );
    for wrong in [
        "",
        "nodes = []\n",
        "outside = \"\"\n",
        "nodes = [\"send.delay\"]\noutside = \"both\"\n",
        "nodes = [\"send.echo\"]\n",
    ] {
        assert!(
            matches!(group(wrong), Err(LoadError::CostGroups(_))),
            "{wrong:?}"
        );
    }
}
