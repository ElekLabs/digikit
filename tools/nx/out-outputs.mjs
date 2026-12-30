// A cached target never declares an output under out/: out/ is one folder shared by every lane through a symlink, so lanes would overwrite each other's
// outputs, and a restore through the symlink can replace it with a real directory. Outputs go under dist/ (each lane's own).
const OUT = /^\{workspaceRoot\}\/out(\/|$)/;

// The problems in `nodes` (the resolved project graph): one line per target output under out/, naming the target.
export const outOutputProblems = (nodes) =>
  Object.values(nodes).flatMap((node) =>
    Object.entries(node.data.targets ?? {}).flatMap(([target, def]) =>
      (def.outputs ?? [])
        .filter((o) => OUT.test(o))
        .map((o) => `${node.name}:${target} declares the output ${o}: use dist/, out/ is shared across lanes`),
    ),
  );
