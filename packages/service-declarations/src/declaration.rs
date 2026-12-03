/// The declarations of the `init` of a service file without its `setup`: `dk_svc_declare` of the file's glue, over a context pointer, 0 for success.
pub type DeclareFn = unsafe fn(*mut u8) -> i32;

/// One service file of the repository: the service it provides, its module and what its `init` declares.
#[derive(Clone, Copy)]
pub struct Declaration {
    service: &'static str,
    module: &'static str,
    declare: DeclareFn,
}

impl Declaration {
    pub const fn new(service: &'static str, module: &'static str, declare: DeclareFn) -> Self {
        Self {
            service,
            module,
            declare,
        }
    }

    /// The name of the service the file provides.
    pub fn service(&self) -> &'static str {
        self.service
    }

    /// The module id of the service file (its Nx project), for example `core/services/fx`.
    pub fn module(&self) -> &'static str {
        self.module
    }

    /// The name of the packed file without its extension: the last segment of the module id.
    pub fn leaf(&self) -> &'static str {
        self.module.rsplit('/').next().unwrap_or(self.module)
    }

    pub fn declare(&self) -> DeclareFn {
        self.declare
    }
}
