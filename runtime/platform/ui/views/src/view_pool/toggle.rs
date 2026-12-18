//! `toggle`: one verb that shows and hides a page.

use super::ViewPool;
use crate::open_error::OpenError;
use crate::view_desc::ViewDesc;
use crate::view_handle::ViewHandle;

impl ViewPool {
    /// Closes the view `owner` has open with the `id` of `desc` and gives `None`; when it has none, opens it as `open` does and gives its handle.
    pub fn toggle(&self, owner: usize, desc: ViewDesc) -> Result<Option<ViewHandle>, OpenError> {
        desc.check()?;
        match self.find(owner, &desc) {
            Some(open) => {
                self.close(open);
                Ok(None)
            }
            None => self.open(owner, desc).map(Some),
        }
    }
}
