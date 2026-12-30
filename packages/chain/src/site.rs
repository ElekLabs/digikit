//! `Site`: a point where digikit may take over a stage.

use crate::route::Route;

/// Where code at a site runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    Isr,
    Task,
}

impl Context {
    /// The context named so in device data.
    pub fn from_name(name: &str) -> Option<Context> {
        match name {
            "isr" => Some(Context::Isr),
            "task" => Some(Context::Task),
            _ => None,
        }
    }
}

/// A site: bound to a stage and to a firmware anchor by name (never an address), serving exactly one route, seeing one bus.
/// Two sites may share an anchor: the model does not hide that one hook serves both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Site<'a> {
    id: &'a str,
    stage: &'a str,
    anchor: &'a str,
    serves: Route,
    context: Context,
    bus: &'a str,
    budget: Option<u32>,
}

impl<'a> Site<'a> {
    pub(crate) const EMPTY: Site<'static> =
        Site::new("", "", "", Route::Master, Context::Task, "", None);

    pub const fn new(
        id: &'a str,
        stage: &'a str,
        anchor: &'a str,
        serves: Route,
        context: Context,
        bus: &'a str,
        budget: Option<u32>,
    ) -> Site<'a> {
        Site {
            id,
            stage,
            anchor,
            serves,
            context,
            bus,
            budget,
        }
    }

    pub const fn id(&self) -> &'a str {
        self.id
    }

    /// The id of the stage this site binds to.
    pub const fn stage(&self) -> &'a str {
        self.stage
    }

    /// The anchor name in `ports/`.
    pub const fn anchor(&self) -> &'a str {
        self.anchor
    }

    pub const fn serves(&self) -> Route {
        self.serves
    }

    pub const fn context(&self) -> Context {
        self.context
    }

    /// The id of the bus seen at the site: one the stage reads or writes.
    pub const fn bus(&self) -> &'a str {
        self.bus
    }

    /// The cost the site can carry, in the units of the wishes placed on it; `None`: not bounded in the model.
    pub const fn budget(&self) -> Option<u32> {
        self.budget
    }

    /// Whether the site serves `route`.
    pub fn supports(&self, route: Route) -> bool {
        self.serves == route
    }
}
