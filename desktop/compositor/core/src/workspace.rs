use std::fmt;

/// Identifier of a workspace. Monotonic within a session and never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkspaceId(u32);

impl WorkspaceId {
    pub const fn new(value: u32) -> Self {
        WorkspaceId(value)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for WorkspaceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    pub id: WorkspaceId,
    /// Display name. Defaults to the ordinal, and may be renamed by the user.
    pub name: String,
}

/// The ordered set of workspaces in a session.
///
/// There is always at least one workspace: removing the last one is refused
/// rather than silently creating a replacement, so callers can rely on
/// `WorkspaceSet::active` never failing.
#[derive(Debug, Clone)]
pub struct WorkspaceSet {
    workspaces: Vec<Workspace>,
    active: usize,
    next_id: u32,
}

impl WorkspaceSet {
    /// Creates a set with `count` workspaces (minimum one).
    pub fn new(count: usize) -> Self {
        let count = count.max(1);
        let mut set = WorkspaceSet {
            workspaces: Vec::with_capacity(count),
            active: 0,
            next_id: 1,
        };
        for _ in 0..count {
            let id = set.allocate_id();
            set.workspaces.push(Workspace {
                id,
                name: id.get().to_string(),
            });
        }
        set
    }

    fn allocate_id(&mut self) -> WorkspaceId {
        let id = WorkspaceId::new(self.next_id);
        self.next_id += 1;
        id
    }

    pub fn len(&self) -> usize {
        self.workspaces.len()
    }

    pub fn is_empty(&self) -> bool {
        self.workspaces.is_empty()
    }

    pub fn workspaces(&self) -> &[Workspace] {
        &self.workspaces
    }

    pub fn active(&self) -> &Workspace {
        &self.workspaces[self.active]
    }

    pub fn active_id(&self) -> WorkspaceId {
        self.active().id
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn ids(&self) -> Vec<WorkspaceId> {
        self.workspaces.iter().map(|w| w.id).collect()
    }

    pub fn get(&self, id: WorkspaceId) -> Option<&Workspace> {
        self.workspaces.iter().find(|w| w.id == id)
    }

    pub fn contains(&self, id: WorkspaceId) -> bool {
        self.get(id).is_some()
    }

    fn index_of(&self, id: WorkspaceId) -> Option<usize> {
        self.workspaces.iter().position(|w| w.id == id)
    }

    /// Switches to a workspace. Returns false for an unknown id.
    pub fn activate(&mut self, id: WorkspaceId) -> bool {
        match self.index_of(id) {
            Some(index) => {
                self.active = index;
                true
            }
            None => false,
        }
    }

    /// Activates the next workspace, wrapping at the end.
    pub fn next_workspace(&mut self) -> WorkspaceId {
        self.active = (self.active + 1) % self.workspaces.len();
        self.active_id()
    }

    /// Activates the previous workspace, wrapping at the start.
    pub fn previous_workspace(&mut self) -> WorkspaceId {
        self.active = (self.active + self.workspaces.len() - 1) % self.workspaces.len();
        self.active_id()
    }

    /// Adds a workspace at the end of the strip.
    pub fn create(&mut self, name: impl Into<String>) -> WorkspaceId {
        let id = self.allocate_id();
        let name = name.into();
        let name = if name.trim().is_empty() {
            id.get().to_string()
        } else {
            name
        };
        self.workspaces.push(Workspace { id, name });
        id
    }

    /// Removes a workspace.
    ///
    /// Refused when it is the only one left. If the active workspace is
    /// removed, the neighbour to its left becomes active.
    pub fn remove(&mut self, id: WorkspaceId) -> bool {
        if self.workspaces.len() <= 1 {
            return false;
        }
        let Some(index) = self.index_of(id) else {
            return false;
        };
        self.workspaces.remove(index);
        if self.active >= self.workspaces.len() {
            self.active = self.workspaces.len() - 1;
        } else if index <= self.active {
            self.active = self.active.saturating_sub(1).min(self.workspaces.len() - 1);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_requested_count() {
        let set = WorkspaceSet::new(4);
        assert_eq!(set.len(), 4);
        assert_eq!(set.active_index(), 0);
        let names: Vec<&str> = set.workspaces().iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, vec!["1", "2", "3", "4"]);
    }

    #[test]
    fn always_has_at_least_one() {
        let set = WorkspaceSet::new(0);
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn activation_by_id() {
        let mut set = WorkspaceSet::new(3);
        let ids = set.ids();
        assert!(set.activate(ids[2]));
        assert_eq!(set.active_id(), ids[2]);
        assert!(!set.activate(WorkspaceId::new(999)));
        assert_eq!(set.active_id(), ids[2]);
    }

    #[test]
    fn next_and_previous_wrap() {
        let mut set = WorkspaceSet::new(3);
        let ids = set.ids();
        assert_eq!(set.next_workspace(), ids[1]);
        assert_eq!(set.next_workspace(), ids[2]);
        assert_eq!(set.next_workspace(), ids[0]);
        assert_eq!(set.previous_workspace(), ids[2]);
    }

    #[test]
    fn create_appends_and_names() {
        let mut set = WorkspaceSet::new(1);
        let id = set.create("Scratch");
        assert_eq!(set.len(), 2);
        assert_eq!(set.get(id).unwrap().name, "Scratch");
        let blank = set.create("   ");
        assert_eq!(set.get(blank).unwrap().name, blank.get().to_string());
    }

    #[test]
    fn remove_refuses_last() {
        let mut set = WorkspaceSet::new(1);
        assert!(!set.remove(set.active_id()));
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn remove_active_selects_neighbour() {
        let mut set = WorkspaceSet::new(3);
        let ids = set.ids();
        set.activate(ids[1]);
        assert!(set.remove(ids[1]));
        assert_eq!(set.len(), 2);
        assert_eq!(set.active_id(), ids[0]);

        // Removing the last workspace while it is active falls back to the new last.
        set.activate(ids[2]);
        assert!(set.remove(ids[2]));
        assert_eq!(set.active_id(), ids[0]);
    }

    #[test]
    fn ids_are_never_reused() {
        let mut set = WorkspaceSet::new(2);
        let ids = set.ids();
        set.remove(ids[0]);
        let new_id = set.create("later");
        assert!(!ids.contains(&new_id));
    }
}
