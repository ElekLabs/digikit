use super::PackageGraph;
use crate::node::{Api, Need, Node};
use crate::refusal::Refusal;
use crate::{PackageId, MAX_PACKAGES};
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;
use dkheader::{tag, PackageHeader};
use dkrt_abi::version::core_meets;

impl PackageGraph {
    /// The graph of the packages whose header tables are given (`dkheader` reads them: a service's `PROVIDES` is its API, the `NEEDS` are the needs).
    ///
    /// `core_apis` are the APIs the core and the image provide without a package (the `runtime` floor and the services built in). A need on one of them
    /// leaves no edge: a hard need of a version newer than the API's is [`Refusal::Incompatible`] for its package, a soft one is dropped. Every other need is
    /// resolved against the services of the graph (a need of 0 is any version, any other is met by `dkrt_abi::version::provider_meets`), so a hard need that nothing meets is refused later by [`PackageGraph::bring_up_order`]. A package that emits keys for a record
    /// kind (`KEYS`) comes up after the package that declares it (`KINDS`); a service only after services.
    ///
    /// A table that does not parse, or a package with more than one `PROVIDES` item, is [`Refusal::BadTable`]; the other refusals are those of
    /// [`PackageGraph::from_nodes`], except that a hard need above an API of the core, a cycle and a second service of one name refuse the package alone: it is a
    /// node with a defect that [`PackageGraph::bring_up_order`] reports for it, and a cycle or a duplicate leaves the package without edges.
    pub fn from_tables(
        packages: &[(PackageId, &[u8])],
        core_apis: &[Api],
    ) -> Result<PackageGraph, Refusal> {
        let mut g = MaybeUninit::<PackageGraph>::uninit();
        // SAFETY: `init_from_tables` writes the whole graph before it answers, also when it refuses
        unsafe {
            PackageGraph::init_from_tables(g.as_mut_ptr(), packages, core_apis)?;
            Ok(g.assume_init())
        }
    }

    /// [`PackageGraph::from_tables`] into the graph at `out`, with no copy of it on the stack (a graph is 1.6 KB; the boot's stack is shared with the firmware). A refusal leaves
    /// the graph at `out` empty or unusable: callers that keep the old graph build into a place of their own first.
    ///
    /// # Safety
    /// `out` is valid for writes of a graph and not read while this runs.
    pub unsafe fn init_from_tables(
        out: *mut PackageGraph,
        packages: &[(PackageId, &[u8])],
        core_apis: &[Api],
    ) -> Result<(), Refusal> {
        // slot by slot: a copy of a constant would be built on the stack first
        let nodes = addr_of_mut!((*out).nodes).cast::<Node>();
        for i in 0..MAX_PACKAGES {
            nodes.add(i).write(Node::new(PackageId(0)));
        }
        addr_of_mut!((*out).len).write(0);
        let g = &mut *out;
        if packages.len() > MAX_PACKAGES {
            return Err(Refusal::TooManyPackages);
        }
        for (i, (id, bytes)) in packages.iter().enumerate() {
            g.nodes[i] = node_of(*id, bytes, core_apis)?;
        }
        g.len = packages.len();
        g.link_kind_owners(packages);
        // the packages of a cycle, or a second service of one name, are refused alone: they are marked and stripped of their edges, so that the others still load (a
        // consumer of one then finds its service unmet). The other refusals are the graph's.
        loop {
            match g.validate() {
                Err(Refusal::Cycle { package }) => g.mark_cycle(package),
                Err(why @ Refusal::DuplicateService { package, .. }) => g.mark_defect(package, why),
                other => return other,
            }
        }
    }

    /// Gives each package that emits keys for a record kind of a service an edge to the package that provides the service and declares the kind. The packages are the same as `nodes`, in the same order.
    fn link_kind_owners(&mut self, packages: &[(PackageId, &[u8])]) {
        for (i, (_, bytes)) in packages.iter().enumerate() {
            let Ok(emitter) = PackageHeader::parse(bytes) else {
                continue;
            };
            let mut gi = 0;
            while let Some(group) = emitter.group_ref(gi) {
                gi += 1;
                let (service, kind) = (group.service, group.kind);
                for (j, (owner, theirs)) in packages.iter().enumerate() {
                    // a service waits for services only: all of them come up before the modules
                    let allowed = j != i
                        && (self.nodes[i].provides().is_none()
                            || self.nodes[j].provides().is_some());
                    // a kind is local to its service: the package that declares it is the one that provides `service`
                    let declares = PackageHeader::parse(theirs).is_ok_and(|k| {
                        k.provides().any(|(name, _)| name == service)
                            && (0..k.count(tag::KINDS))
                                .any(|n| k.words(tag::KINDS, n).is_some_and(|w| w.0 == kind))
                    });
                    if allowed && declares {
                        self.nodes[i] = self.nodes[i].after_owner(*owner);
                    }
                }
            }
        }
    }
}

fn node_of(id: PackageId, bytes: &[u8], core_apis: &[Api]) -> Result<Node, Refusal> {
    let bad = Refusal::BadTable { package: id };
    let keys = PackageHeader::parse(bytes).map_err(|_| bad)?;
    let mut node = Node::new(id);
    match keys.count(tag::PROVIDES) {
        0 => {}
        1 => {
            let (service, version, _) = keys.words(tag::PROVIDES, 0).ok_or(bad)?;
            node = node.providing(Api::new(service, version));
        }
        _ => return Err(bad),
    }
    Ok(with_needs(
        node,
        keys.platform_needs(),
        keys.needs(),
        core_apis,
    ))
}

/// `node` with the needs of a header table: the platform capability needs, then the service needs.
///
/// A platform need (`NEEDS` bit 1) names a capability of the image, never a service: only `core_apis` (the platform set) can meet it. A hard one that the image lacks is
/// `Unmet` for its package, one the image has at an older version `Incompatible`; a soft one is dropped. A service need on an API of the core leaves no edge (a hard one
/// of a newer version than the API's is `Incompatible`); every other need is a need of the graph.
fn with_needs(
    mut node: Node,
    platform_needs: impl Iterator<Item = dkheader::Need>,
    needs: impl Iterator<Item = dkheader::Need>,
    core_apis: &[Api],
) -> Node {
    let id = node.id();
    for need in platform_needs {
        match core_apis.iter().find(|a| a.name() == need.service) {
            Some(a) if core_meets(a.version(), need.min_version) => {}
            Some(_) if need.hard => node.set_defect(Refusal::Incompatible {
                package: id,
                service: need.service,
            }),
            None if need.hard => node.set_defect(Refusal::Unmet {
                package: id,
                service: need.service,
            }),
            _ => {}
        }
    }
    for need in needs {
        let core = core_apis.iter().find(|a| a.name() == need.service);
        match core {
            Some(a) if core_meets(a.version(), need.min_version) => continue,
            Some(_) if need.hard => {
                node.set_defect(Refusal::Incompatible {
                    package: id,
                    service: need.service,
                });
                continue;
            }
            Some(_) => continue,
            None => {}
        }
        let n = if need.hard {
            Need::new(need.service, need.min_version)
        } else {
            Need::soft(need.service, need.min_version)
        };
        node = node.needing(n);
    }
    node
}

impl PackageGraph {
    /// Whether a module whose header lists the hard needs `services` and `platform` can come up next to the services `providers` (name hashes: the files that are on the card
    /// or loaded) and the capabilities of the core: the planner's own check (`from_tables` and `bring_up_order` over a graph of the module and its providers), for a module
    /// whose table is not at hand (the menu reads only its needs). A provider is judged by its name: a file's own version is not read, so a service on the card that is too
    /// old for a need is not told apart here (it is `Incompatible` at the boot). `Err` is the planner's refusal; a need nothing provides is [`Refusal::Unmet`].
    pub fn check_needs(
        services: &[dkheader::Need],
        platform: &[dkheader::Need],
        providers: &[u32],
        core_apis: &[Api],
    ) -> Result<(), Refusal> {
        let module = PackageId(0);
        let mut nodes = [Node::new(module); MAX_PACKAGES];
        nodes[0] = with_needs(
            Node::new(module),
            platform.iter().copied(),
            services.iter().copied(),
            core_apis,
        );
        let n = providers.len().min(MAX_PACKAGES - 1);
        for (i, name) in providers[..n].iter().enumerate() {
            nodes[i + 1] = Node::new(PackageId(i as u8 + 1)).providing(Api::new(*name, 0));
        }
        let g = PackageGraph::from_nodes(&nodes[..n + 1])?;
        g.bring_up_order(&[module], &crate::LiveSet::new())
            .map(|_| ())
    }
}

#[cfg(test)]
mod tests;
