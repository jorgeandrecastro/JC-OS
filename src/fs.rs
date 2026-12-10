use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::collections::BTreeMap;
use spin::Mutex;
use lazy_static::lazy_static;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum NodeType {
    File,
    Directory,
}
#[allow(dead_code)]
pub struct Inode {
    pub uid: u32,
    pub permissions: u16,
    pub node_type: NodeType,
}

pub struct File {
    pub inode: Inode,
    pub data: Vec<u8>,
}

pub struct Directory {
    pub inode: Inode,
    pub entries: BTreeMap<String, FsNode>,
}

pub enum FsNode {
    File(File),
    Directory(Directory),
}

pub struct RamFileSystem {
    pub root: Directory,
    pub cwd: Vec<String>,
}

lazy_static! {
    pub static ref FS: Mutex<RamFileSystem> = Mutex::new(RamFileSystem::new());
}

impl RamFileSystem {
    pub fn new() -> Self {
        Self {
            root: Directory {
                inode: Inode { uid: 0, permissions: 0o755, node_type: NodeType::Directory },
                entries: BTreeMap::new(),
            },
            cwd: Vec::new(),
        }
    }

    fn perm_bits(inode: &Inode, uid: u32) -> u16 {
        if uid == 0 { 0o7 }
        else if inode.uid == uid { (inode.permissions >> 6) & 0o7 }
        else { inode.permissions & 0o7 }
    }
    fn can_read(inode: &Inode, uid: u32) -> bool { Self::perm_bits(inode, uid) & 0o4 != 0 }
    fn can_write(inode: &Inode, uid: u32) -> bool { Self::perm_bits(inode, uid) & 0o2 != 0 }
    fn can_exec(inode: &Inode, uid: u32) -> bool { Self::perm_bits(inode, uid) & 0o1 != 0 }

    fn get_current_dir(&self) -> &Directory {
        let mut curr = &self.root;
        for segment in &self.cwd {
            if let Some(FsNode::Directory(next_dir)) = curr.entries.get(segment) {
                curr = next_dir;
            }
        }
        curr
    }

    /// CORRECTION : Navigation mutable compatible avec le Borrow Checker Rust
    fn get_current_dir_mut(&mut self) -> &mut Directory {
        let mut curr = &mut self.root;
        for segment in self.cwd.iter() {
            // Cette astuce de "re-binding" permet de descendre sans bloquer les mutables
            let next = if let Some(FsNode::Directory(ref mut next_dir)) = curr.entries.get_mut(segment) {
                next_dir as *mut Directory
            } else {
                curr as *mut Directory
            };
            unsafe { curr = &mut *next; }
        }
        curr
    }

    pub fn look(&self, uid: u32) -> Result<Vec<(String, NodeType)>, &'static str> {
        let current_dir = self.get_current_dir();
        if !Self::can_read(&current_dir.inode, uid) {
            return Err("Permission denied");
        }
        Ok(current_dir.entries.iter()
            .map(|(name, node)| {
                let t = match node {
                    FsNode::File(_) => NodeType::File,
                    FsNode::Directory(_) => NodeType::Directory,
                };
                (name.clone(), t)
            })
            .collect())
    }

    pub fn write_file(&mut self, name: &str, content: &str, uid: u32) -> Result<(), &'static str> {
        self.write_file_bytes(name, content.as_bytes(), uid)
    }

    pub fn write_file_bytes(&mut self, name: &str, content: &[u8], uid: u32) -> Result<(), &'static str> {
        let current_dir = self.get_current_dir_mut();
        let existing = current_dir.entries.get(name).map(|n| match n {
            FsNode::File(f) => Ok((f.inode.uid, f.inode.permissions)),
            FsNode::Directory(_) => Err("Is a directory"),
        });

        let (owner, perms) = match existing {
            Some(Ok(v)) => v,
            Some(Err(e)) => return Err(e),
            None => {
                if !Self::can_write(&current_dir.inode, uid) { return Err("Permission denied"); }
                current_dir.entries.insert(name.to_string(), FsNode::File(File {
                    inode: Inode { uid, permissions: 0o644, node_type: NodeType::File },
                    data: content.to_vec(),
                }));
                return Ok(());
            }
        };

        let target = Inode { uid: owner, permissions: perms, node_type: NodeType::File };
        if !Self::can_write(&target, uid) { return Err("Permission denied"); }
        current_dir.entries.insert(name.to_string(), FsNode::File(File {
            inode: Inode { uid: owner, permissions: perms, node_type: NodeType::File },
            data: content.to_vec(),
        }));
        Ok(())
    }

    pub fn read_file(&self, name: &str, uid: u32) -> Result<String, &'static str> {
        let bytes = self.read_file_bytes(name, uid)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    pub fn read_file_bytes(&self, name: &str, uid: u32) -> Result<Vec<u8>, &'static str> {
        let current_dir = self.get_current_dir();
        if !Self::can_exec(&current_dir.inode, uid) {
            return Err("Permission denied");
        }
        match current_dir.entries.get(name) {
            Some(FsNode::File(f)) => {
                if !Self::can_read(&f.inode, uid) { return Err("Permission denied"); }
                Ok(f.data.clone())
            }
            Some(FsNode::Directory(_)) => Err("Is a directory"),
            None => Err("File not found"),
        }
    }

    pub fn remove_file(&mut self, name: &str, uid: u32) -> Result<(), &'static str> {
        let current_dir = self.get_current_dir_mut();
        if !Self::can_write(&current_dir.inode, uid) {
            return Err("Permission denied");
        }
        match current_dir.entries.get(name) {
            Some(_) => { current_dir.entries.remove(name); Ok(()) }
            None => Err("File not found"),
        }
    }

    pub fn room(&mut self, name: &str, uid: u32) -> Result<(), &'static str> {
        let current_dir = self.get_current_dir_mut();
        if !Self::can_write(&current_dir.inode, uid) {
            return Err("Permission denied");
        }
        if current_dir.entries.contains_key(name) {
            return Err("The name already exists");
        }
        let new_dir = FsNode::Directory(Directory {
            inode: Inode { uid, permissions: 0o755, node_type: NodeType::Directory },
            entries: BTreeMap::new(),
        });
        current_dir.entries.insert(name.to_string(), new_dir);
        Ok(())
    }

    pub fn open(&mut self, path: &str, uid: u32) -> Result<(), &'static str> {
        match path {
            "/" => { self.cwd.clear(); Ok(()) },
            ".." => { self.cwd.pop(); Ok(()) },
            _ => {
                let can_enter = {
                    let current_dir = self.get_current_dir();
                    match current_dir.entries.get(path) {
                        Some(FsNode::Directory(d)) => {
                            if !Self::can_exec(&d.inode, uid) { Err("Permission denied") }
                            else { Ok(()) }
                        }
                        Some(_) => Err("Not a directory"),
                        None => Err("Not a directory or does not exist"),
                    }
                };
                can_enter?;
                self.cwd.push(path.to_string());
                Ok(())
            }
        }
    }

    pub fn get_stats(&self) -> (usize, usize) {
        fn traverse(dir: &Directory) -> (usize, usize) {
            let mut count = 0;
            let mut size = 0;
            for node in dir.entries.values() {
                match node {
                    FsNode::File(f) => { count += 1; size += f.data.len(); },
                    FsNode::Directory(d) => {
                        let (c, s) = traverse(d);
                        count += c; size += s;
                    }
                }
            }
            (count, size)
        }
        traverse(&self.root)
    }
}