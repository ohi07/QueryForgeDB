//! In-memory B+ tree. Branch slots store (subtree minimum, child page ID).
//! Leaf slots store (key, row ID). One overflow slot simplifies splitting.
const CAP: usize = 8;
const MIN: usize = CAP / 2;
type Slot = (i64, usize);

#[derive(Default)]
struct Page {
    slots: [Slot; CAP + 1],
    len: usize,
    branch: bool,
    next: Option<usize>,
}

impl Page {
    fn items(&self) -> &[Slot] {
        &self.slots[..self.len]
    }

    fn insert(&mut self, i: usize, slot: Slot) {
        self.slots.copy_within(i..self.len, i + 1);
        self.slots[i] = slot;
        self.len += 1;
    }

    fn remove(&mut self, i: usize) -> Slot {
        let slot = self.slots[i];
        self.slots.copy_within(i + 1..self.len, i);
        self.len -= 1;
        slot
    }

    fn child(&self, key: i64) -> usize {
        self.items()
            .partition_point(|s| s.0 <= key)
            .saturating_sub(1)
    }
}

/// Unique integer keys mapped to row positions. Page IDs are private to the arena.
pub struct BPlusTree {
    pages: Vec<Page>,
    free: Vec<usize>,
    root: usize,
}

impl Default for BPlusTree {
    fn default() -> Self {
        Self {
            pages: vec![Page::default()],
            free: Vec::new(),
            root: 0,
        }
    }
}

impl BPlusTree {
    fn allocate(&mut self, page: Page) -> usize {
        if let Some(id) = self.free.pop() {
            self.pages[id] = page;
            id
        } else {
            self.pages.push(page);
            self.pages.len() - 1
        }
    }

    fn link(&self, id: usize) -> Slot {
        (self.pages[id].slots[0].0, id)
    }

    fn leaf(&self, key: i64) -> usize {
        let mut id = self.root;
        while self.pages[id].branch {
            let p = &self.pages[id];
            id = p.slots[p.child(key)].1;
        }
        id
    }

    pub fn get(&self, key: i64) -> Option<usize> {
        let slots = self.pages[self.leaf(key)].items();
        let i = slots.binary_search_by_key(&key, |s| s.0).ok()?;
        Some(slots[i].1)
    }

    /// Inclusive bounds. Descend once and follow leaf links.
    pub fn range(&self, low: i64, high: i64) -> Vec<(i64, usize)> {
        let mut result = Vec::new();
        let mut cursor = Some(self.leaf(low));
        while let Some(id) = cursor {
            let page = &self.pages[id];
            for &slot in page.items() {
                if slot.0 > high {
                    return result;
                }
                if slot.0 >= low {
                    result.push(slot);
                }
            }
            cursor = page.next;
        }
        result
    }

    /// Return the previous row ID when replacing an existing key.
    pub fn insert(&mut self, key: i64, row: usize) -> Option<usize> {
        let old = self.put(self.root, key, row);
        if self.pages[self.root].len > CAP {
            let right = self.split(self.root);
            let mut top = Page {
                branch: true,
                ..Page::default()
            };
            top.insert(0, self.link(self.root));
            top.insert(1, self.link(right));
            self.root = self.allocate(top);
        }
        old
    }

    fn put(&mut self, id: usize, key: i64, row: usize) -> Option<usize> {
        let p = &mut self.pages[id];
        if !p.branch {
            match p.items().binary_search_by_key(&key, |s| s.0) {
                Ok(i) => return Some(std::mem::replace(&mut p.slots[i].1, row)),
                Err(i) => p.insert(i, (key, row)),
            }
            return None;
        }
        let i = p.child(key);
        let child = p.slots[i].1;
        let old = self.put(child, key, row);
        self.pages[id].slots[i] = self.link(child);
        if self.pages[child].len > CAP {
            let right = self.split(child);
            let slot = self.link(right);
            self.pages[id].insert(i + 1, slot);
        }
        old
    }

    fn split(&mut self, id: usize) -> usize {
        let p = &mut self.pages[id];
        let mut right = Page {
            len: p.len - MIN,
            branch: p.branch,
            next: p.next,
            ..Page::default()
        };
        right.slots[..right.len].copy_from_slice(&p.items()[MIN..]);
        p.len = MIN;
        let sibling = self.allocate(right);
        if !self.pages[id].branch {
            self.pages[id].next = Some(sibling);
        }
        sibling
    }

    pub fn remove(&mut self, key: i64) -> Option<usize> {
        let removed = self.erase(self.root, key)?;
        let top = &self.pages[self.root];
        if top.branch && top.len == 1 {
            self.free.push(self.root);
            self.root = top.slots[0].1;
        }
        Some(removed)
    }

    fn erase(&mut self, id: usize, key: i64) -> Option<usize> {
        let p = &mut self.pages[id];
        if !p.branch {
            let i = p.items().binary_search_by_key(&key, |s| s.0).ok()?;
            return Some(p.remove(i).1);
        }
        let i = p.child(key);
        let child = p.slots[i].1;
        let old = self.erase(child, key)?;
        self.pages[id].slots[i] = self.link(child);
        if self.pages[child].len < MIN {
            self.repair(id, i.saturating_sub(1));
        }
        Some(old)
    }

    // Both branches and leaves use the same minimum-key representation.
    fn repair(&mut self, parent: usize, i: usize) {
        let left = self.pages[parent].slots[i].1;
        let right = self.pages[parent].slots[i + 1].1;
        let n = self.pages[left].len;
        if n + self.pages[right].len <= CAP {
            let other = std::mem::take(&mut self.pages[right]);
            let p = &mut self.pages[left];
            p.slots[n..n + other.len].copy_from_slice(other.items());
            p.len += other.len;
            p.next = other.next;
            self.pages[parent].remove(i + 1);
            self.free.push(right);
        } else {
            if n < MIN {
                let first = self.pages[right].remove(0);
                self.pages[left].insert(n, first);
            } else {
                let last = self.pages[left].remove(n - 1);
                self.pages[right].insert(0, last);
            }
            self.pages[parent].slots[i + 1] = self.link(right);
        }
        self.pages[parent].slots[i] = self.link(left);
    }
}
