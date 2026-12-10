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
        let mut fs = Self {
            root: Directory {
                inode: Inode { uid: 0, permissions: 0o755, node_type: NodeType::Directory },
                entries: BTreeMap::new(),
            },
            cwd: Vec::new(),
        };
        // seed a default tinyML model (v1: 13 bytes)
        let _ = fs.mkdir_p("/models", 0);
        let model: [u8; 13] = [3u8, 0xFEu8, 1u8, 4u8, 0,0, 5,0, 0xFD,0xFF, 2,0, 16,];
        let _ = fs.write_file_bytes("/models/pid.bin", &model, 0);
        fs
    }

    fn mkdir_p(&mut self, path: &str, uid: u32) -> Result<(), &'static str> {
        let parts = self.normalize_path(path)?;
        let mut curr = &mut self.root;
        for seg in parts {
            let exists_dir = matches!(curr.entries.get(&seg), Some(FsNode::Directory(_)));
            if !exists_dir {
                if curr.entries.contains_key(&seg) { return Err("Name exists"); }
                curr.entries.insert(seg.clone(), FsNode::Directory(Directory {
                    inode: Inode { uid, permissions: 0o755, node_type: NodeType::Directory },
                    entries: BTreeMap::new(),
                }));
            }
            curr = match curr.entries.get_mut(&seg) { Some(FsNode::Directory(d)) => d, _ => return Err("Not a directory") };
        }
        Ok(())
    }

    fn perm_bits(inode: &Inode, uid: u32) -> u16 {
        if uid == 0 { 0o7 }
        else if inode.uid == uid { (inode.permissions >> 6) & 0o7 }
        else { inode.permissions & 0o7 }
    }
    fn can_read(inode: &Inode, uid: u32) -> bool { Self::perm_bits(inode, uid) & 0o4 != 0 }
    fn can_write(inode: &Inode, uid: u32) -> bool { Self::perm_bits(inode, uid) & 0o2 != 0 }
    fn can_exec(inode: &Inode, uid: u32) -> bool { Self::perm_bits(inode, uid) & 0o1 != 0 }

    fn normalize_path(&self, path: &str) -> Result<Vec<String>, &'static str> {
        let mut parts: Vec<String> = if path.starts_with('/') { Vec::new() } else { self.cwd.clone() };
        for seg in path.split('/') {
            if seg.is_empty() || seg == "." { continue; }
            if seg == ".." { parts.pop(); continue; }
            parts.push(seg.to_string());
        }
        Ok(parts)
    }

    fn dir_for(&self, parts: &[String]) -> Result<&Directory, &'static str> {
        let mut curr = &self.root;
        for seg in parts {
            match curr.entries.get(seg) {
                Some(FsNode::Directory(d)) => curr = d,
                Some(_) => return Err("Not a directory"),
                None => return Err("Not found"),
            }
        }
        Ok(curr)
    }

    fn dir_for_mut(&mut self, parts: &[String]) -> Result<&mut Directory, &'static str> {
        let mut curr = &mut self.root;
        for seg in parts {
            let next = match curr.entries.get_mut(seg) {
                Some(FsNode::Directory(ref mut d)) => d as *mut Directory,
                Some(_) => return Err("Not a directory"),
                None => return Err("Not found"),
            };
            unsafe { curr = &mut *next; }
        }
        Ok(curr)
    }

    fn check_traverse(&self, parts: &[String], uid: u32) -> Result<(), &'static str> {
        let mut curr = &self.root;
        for seg in parts {
            if !Self::can_exec(&curr.inode, uid) { return Err("Permission denied"); }
            curr = match curr.entries.get(seg) {
                Some(FsNode::Directory(d)) => d,
                Some(_) => return Err("Not a directory"),
                None => return Err("Not found"),
            };
        }
        Ok(())
    }

    fn get_current_dir(&self) -> &Directory {
        let mut curr = &self.root;
        for segment in &self.cwd {
            if let Some(FsNode::Directory(next_dir)) = curr.entries.get(segment) {
                curr = next_dir;
            }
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

    pub fn look_at(&self, path: &str, uid: u32) -> Result<Vec<(String, NodeType)>, &'static str> {
        let parts = self.normalize_path(path)?;
        self.check_traverse(&parts, uid)?;
        let dir = self.dir_for(&parts)?;
        if !Self::can_read(&dir.inode, uid) { return Err("Permission denied"); }
        Ok(dir.entries.iter().map(|(name,node)| {
            let t = match node { FsNode::File(_) => NodeType::File, FsNode::Directory(_) => NodeType::Directory };
            (name.clone(), t)
        }).collect())
    }

    fn split_parent_name(&self, path: &str) -> Result<(Vec<String>, String), &'static str> {
        let parts = self.normalize_path(path)?;
        let name = parts.last().ok_or("Invalid path")?.clone();
        let mut parent = parts;
        parent.pop();
        Ok((parent, name))
    }

    pub fn stat(&self, path: &str, uid: u32) -> Result<(u16, u32, u64, u8), &'static str> {
        let parts = self.normalize_path(path)?;
        if parts.is_empty() {
            // root
            let d = &self.root;
            if !Self::can_read(&d.inode, uid) { return Err("Permission denied"); }
            return Ok((d.inode.permissions, d.inode.uid, 0, 2));
        }
        let (parent_parts, name) = self.split_parent_name(path)?;
        self.check_traverse(&parent_parts, uid)?;
        let parent = self.dir_for(&parent_parts)?;
        match parent.entries.get(&name) {
            Some(FsNode::File(f)) => {
                if !Self::can_read(&f.inode, uid) { return Err("Permission denied"); }
                Ok((f.inode.permissions, f.inode.uid, f.data.len() as u64, 1))
            }
            Some(FsNode::Directory(d)) => {
                if !Self::can_read(&d.inode, uid) { return Err("Permission denied"); }
                Ok((d.inode.permissions, d.inode.uid, 0, 2))
            }
            None => Err("File not found"),
        }
    }

    pub fn write_file(&mut self, name: &str, content: &str, uid: u32) -> Result<(), &'static str> {
        self.write_file_bytes(name, content.as_bytes(), uid)
    }

    pub fn write_file_bytes(&mut self, path: &str, content: &[u8], uid: u32) -> Result<(), &'static str> {
        let (parent_parts, name) = self.split_parent_name(path)?;
        self.check_traverse(&parent_parts, uid)?;
        let parent = self.dir_for_mut(&parent_parts)?;
        let existing = parent.entries.get(&name).map(|n| match n {
            FsNode::File(f) => Ok((f.inode.uid, f.inode.permissions)),
            FsNode::Directory(_) => Err("Is a directory"),
        });

        let (owner, perms) = match existing {
            Some(Ok(v)) => v,
            Some(Err(e)) => return Err(e),
            None => {
                if !Self::can_write(&parent.inode, uid) { return Err("Permission denied"); }
                parent.entries.insert(name, FsNode::File(File {
                    inode: Inode { uid, permissions: 0o644, node_type: NodeType::File },
                    data: content.to_vec(),
                }));
                return Ok(());
            }
        };

        let target = Inode { uid: owner, permissions: perms, node_type: NodeType::File };
        if !Self::can_write(&target, uid) { return Err("Permission denied"); }
        parent.entries.insert(name, FsNode::File(File {
            inode: Inode { uid: owner, permissions: perms, node_type: NodeType::File },
            data: content.to_vec(),
        }));
        Ok(())
    }

    pub fn read_file(&self, name: &str, uid: u32) -> Result<String, &'static str> {
        let bytes = self.read_file_bytes(name, uid)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    pub fn read_file_bytes(&self, path: &str, uid: u32) -> Result<Vec<u8>, &'static str> {
        let (parent_parts, name) = self.split_parent_name(path)?;
        self.check_traverse(&parent_parts, uid)?;
        let parent = self.dir_for(&parent_parts)?;
        match parent.entries.get(&name) {
            Some(FsNode::File(f)) => {
                if !Self::can_read(&f.inode, uid) { return Err("Permission denied"); }
                Ok(f.data.clone())
            }
            Some(FsNode::Directory(_)) => Err("Is a directory"),
            None => Err("File not found"),
        }
    }

    pub fn remove_file(&mut self, path: &str, uid: u32) -> Result<(), &'static str> {
        let (parent_parts, name) = self.split_parent_name(path)?;
        self.check_traverse(&parent_parts, uid)?;
        let parent = self.dir_for_mut(&parent_parts)?;
        if !Self::can_write(&parent.inode, uid) { return Err("Permission denied"); }
        match parent.entries.get(&name) {
            Some(_) => { parent.entries.remove(&name); Ok(()) }
            None => Err("File not found"),
        }
    }

    pub fn room(&mut self, path: &str, uid: u32) -> Result<(), &'static str> {
        let (parent_parts, name) = self.split_parent_name(path)?;
        self.check_traverse(&parent_parts, uid)?;
        let parent = self.dir_for_mut(&parent_parts)?;
        if !Self::can_write(&parent.inode, uid) { return Err("Permission denied"); }
        if parent.entries.contains_key(&name) { return Err("The name already exists"); }
        parent.entries.insert(name, FsNode::Directory(Directory {
            inode: Inode { uid, permissions: 0o755, node_type: NodeType::Directory },
            entries: BTreeMap::new(),
        }));
        Ok(())
    }

    pub fn open(&mut self, path: &str, uid: u32) -> Result<(), &'static str> {
        let parts = self.normalize_path(path)?;
        self.check_traverse(&parts, uid)?;
        // also check exec on target dir
        let target = self.dir_for(&parts)?;
        if !Self::can_exec(&target.inode, uid) { return Err("Permission denied"); }
        self.cwd = parts;
        Ok(())
    }

    pub fn rename_path(&mut self, old: &str, new: &str, uid: u32) -> Result<(), &'static str> {
        let (old_parent_parts, old_name) = self.split_parent_name(old)?;
        let (new_parent_parts, new_name) = self.split_parent_name(new)?;
        self.check_traverse(&old_parent_parts, uid)?;
        self.check_traverse(&new_parent_parts, uid)?;
        // For simplicity require same parent (mv within dir)
        if old_parent_parts != new_parent_parts { return Err("Cross-dir rename not supported"); }
        let parent = self.dir_for_mut(&old_parent_parts)?;
        if !Self::can_write(&parent.inode, uid) { return Err("Permission denied"); }
        if parent.entries.contains_key(&new_name) { return Err("Name exists"); }
        let node = parent.entries.remove(&old_name).ok_or("Not found")?;
        parent.entries.insert(new_name, node);
        Ok(())
    }

    pub fn chmod(&mut self, path: &str, mode: u16, uid: u32) -> Result<(), &'static str> {
        let parts = self.normalize_path(path)?;
        let name = parts.last().ok_or("Invalid path")?.clone();
        let mut parent_parts = parts;
        parent_parts.pop();
        self.check_traverse(&parent_parts, uid)?;
        let parent = self.dir_for_mut(&parent_parts)?;
        let inode = match parent.entries.get_mut(&name) {
            Some(FsNode::File(f)) => &mut f.inode,
            Some(FsNode::Directory(d)) => &mut d.inode,
            None => return Err("Not found"),
        };
        if uid != 0 && inode.uid != uid { return Err("Permission denied"); }
        inode.permissions = mode & 0o777;
        Ok(())
    }

    pub fn chown(&mut self, path: &str, new_uid: u32, uid: u32) -> Result<(), &'static str> {
        if uid != 0 { return Err("Permission denied"); }
        let parts = self.normalize_path(path)?;
        let name = parts.last().ok_or("Invalid path")?.clone();
        let mut parent_parts = parts;
        parent_parts.pop();
        self.check_traverse(&parent_parts, uid)?;
        let parent = self.dir_for_mut(&parent_parts)?;
        let inode = match parent.entries.get_mut(&name) {
            Some(FsNode::File(f)) => &mut f.inode,
            Some(FsNode::Directory(d)) => &mut d.inode,
            None => return Err("Not found"),
        };
        inode.uid = new_uid;
        Ok(())
    }

    pub fn cwd_path(&self) -> String {
        if self.cwd.is_empty() { "/".to_string() } else { alloc::format!("/{}", self.cwd.join("/")) }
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