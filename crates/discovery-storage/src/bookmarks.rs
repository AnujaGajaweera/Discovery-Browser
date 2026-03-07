//! Hierarchical bookmark manager with folders, tags, and import/export.

use discovery_error::{DiscoveryError, StorageError};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A bookmark entry — either a bookmark or a folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: String,
    pub title: String,
    pub url: Option<String>,
    pub parent_id: Option<String>,
    pub is_folder: bool,
    pub tags: Vec<String>,
    pub created_at: i64,
    pub modified_at: i64,
    pub position: u32,
}

/// In-memory bookmark store with hierarchical structure.
pub struct BookmarkStore {
    bookmarks: HashMap<String, Bookmark>,
    next_id: u64,
}

impl BookmarkStore {
    /// Create a new bookmark store with default root folders.
    pub fn new() -> Self {
        let mut store = Self {
            bookmarks: HashMap::new(),
            next_id: 100,
        };

        // Create root folders
        let now = chrono::Utc::now().timestamp();
        let toolbar = Bookmark {
            id: "toolbar".into(),
            title: "Bookmarks Toolbar".into(),
            url: None,
            parent_id: None,
            is_folder: true,
            tags: vec![],
            created_at: now,
            modified_at: now,
            position: 0,
        };
        let other = Bookmark {
            id: "other".into(),
            title: "Other Bookmarks".into(),
            url: None,
            parent_id: None,
            is_folder: true,
            tags: vec![],
            created_at: now,
            modified_at: now,
            position: 1,
        };

        store.bookmarks.insert("toolbar".into(), toolbar);
        store.bookmarks.insert("other".into(), other);
        store
    }

    /// Add a new bookmark.
    pub fn add_bookmark(
        &mut self,
        title: &str,
        url: &str,
        parent_id: &str,
        tags: Vec<String>,
    ) -> Result<String, DiscoveryError> {
        // Verify parent exists and is a folder
        match self.bookmarks.get(parent_id) {
            Some(parent) if parent.is_folder => {}
            Some(_) => {
                return Err(DiscoveryError::Storage(StorageError::BookmarkNotFound {
                    id: format!("{} is not a folder", parent_id),
                }))
            }
            None => {
                return Err(DiscoveryError::Storage(StorageError::BookmarkNotFound {
                    id: parent_id.into(),
                }))
            }
        }

        let id = format!("bm_{}", self.next_id);
        self.next_id += 1;

        let position = self.children_of(parent_id).len() as u32;
        let now = chrono::Utc::now().timestamp();

        let bookmark = Bookmark {
            id: id.clone(),
            title: title.into(),
            url: Some(url.into()),
            parent_id: Some(parent_id.into()),
            is_folder: false,
            tags,
            created_at: now,
            modified_at: now,
            position,
        };

        self.bookmarks.insert(id.clone(), bookmark);
        Ok(id)
    }

    /// Create a new folder.
    pub fn create_folder(
        &mut self,
        title: &str,
        parent_id: &str,
    ) -> Result<String, DiscoveryError> {
        match self.bookmarks.get(parent_id) {
            Some(parent) if parent.is_folder => {}
            _ => {
                return Err(DiscoveryError::Storage(StorageError::BookmarkNotFound {
                    id: parent_id.into(),
                }))
            }
        }

        let id = format!("folder_{}", self.next_id);
        self.next_id += 1;

        let position = self.children_of(parent_id).len() as u32;
        let now = chrono::Utc::now().timestamp();

        let folder = Bookmark {
            id: id.clone(),
            title: title.into(),
            url: None,
            parent_id: Some(parent_id.into()),
            is_folder: true,
            tags: vec![],
            created_at: now,
            modified_at: now,
            position,
        };

        self.bookmarks.insert(id.clone(), folder);
        Ok(id)
    }

    /// Get a bookmark by ID.
    pub fn get(&self, id: &str) -> Option<&Bookmark> {
        self.bookmarks.get(id)
    }

    /// Get all children of a folder, sorted by position.
    pub fn children_of(&self, parent_id: &str) -> Vec<&Bookmark> {
        let mut children: Vec<&Bookmark> = self
            .bookmarks
            .values()
            .filter(|b| b.parent_id.as_deref() == Some(parent_id))
            .collect();
        children.sort_by_key(|b| b.position);
        children
    }

    /// Delete a bookmark or folder (and all children recursively).
    pub fn delete(&mut self, id: &str) -> Result<(), DiscoveryError> {
        // Don't allow deleting root folders
        if id == "toolbar" || id == "other" {
            return Err(DiscoveryError::Storage(StorageError::BookmarkNotFound {
                id: "Cannot delete root folders".into(),
            }));
        }

        // Get children to delete recursively
        let child_ids: Vec<String> = self
            .bookmarks
            .values()
            .filter(|b| b.parent_id.as_deref() == Some(id))
            .map(|b| b.id.clone())
            .collect();

        for child_id in child_ids {
            self.delete(&child_id)?;
        }

        self.bookmarks.remove(id).ok_or_else(|| {
            DiscoveryError::Storage(StorageError::BookmarkNotFound { id: id.into() })
        })?;

        Ok(())
    }

    /// Search bookmarks by title or URL.
    pub fn search(&self, query: &str) -> Vec<&Bookmark> {
        let query_lower = query.to_lowercase();
        self.bookmarks
            .values()
            .filter(|b| {
                b.title.to_lowercase().contains(&query_lower)
                    || b.url
                        .as_ref()
                        .map(|u| u.to_lowercase().contains(&query_lower))
                        .unwrap_or(false)
                    || b.tags.iter().any(|t| t.to_lowercase().contains(&query_lower))
            })
            .collect()
    }

    /// Get all bookmarks with a specific tag.
    pub fn by_tag(&self, tag: &str) -> Vec<&Bookmark> {
        self.bookmarks
            .values()
            .filter(|b| b.tags.iter().any(|t| t == tag))
            .collect()
    }

    /// Get total number of bookmarks (excluding folders).
    pub fn count(&self) -> usize {
        self.bookmarks.values().filter(|b| !b.is_folder).count()
    }

    /// Export bookmarks as HTML (Netscape bookmark format).
    pub fn export_html(&self) -> String {
        let mut html = String::from(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n\
             <META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
             <TITLE>Bookmarks</TITLE>\n\
             <H1>Bookmarks</H1>\n\
             <DL><p>\n",
        );

        for root_id in &["toolbar", "other"] {
            if let Some(folder) = self.get(root_id) {
                self.export_folder(&mut html, folder, 1);
            }
        }

        html.push_str("</DL><p>\n");
        html
    }

    fn export_folder(&self, html: &mut String, folder: &Bookmark, depth: usize) {
        let indent = "    ".repeat(depth);
        html.push_str(&format!("{}<DT><H3>{}</H3>\n", indent, folder.title));
        html.push_str(&format!("{}<DL><p>\n", indent));

        for child in self.children_of(&folder.id) {
            if child.is_folder {
                self.export_folder(html, child, depth + 1);
            } else if let Some(ref url) = child.url {
                html.push_str(&format!(
                    "{}    <DT><A HREF=\"{}\">{}</A>\n",
                    indent, url, child.title
                ));
            }
        }

        html.push_str(&format!("{}</DL><p>\n", indent));
    }
}

impl Default for BookmarkStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_bookmark() {
        let mut store = BookmarkStore::new();
        let id = store
            .add_bookmark("Rust", "https://rust-lang.org", "toolbar", vec!["programming".into()])
            .unwrap();
        let bm = store.get(&id).unwrap();
        assert_eq!(bm.title, "Rust");
        assert_eq!(bm.url.as_deref(), Some("https://rust-lang.org"));
    }

    #[test]
    fn test_create_folder() {
        let mut store = BookmarkStore::new();
        let folder_id = store.create_folder("Dev", "toolbar").unwrap();
        let folder = store.get(&folder_id).unwrap();
        assert!(folder.is_folder);
        assert_eq!(folder.title, "Dev");
    }

    #[test]
    fn test_search() {
        let mut store = BookmarkStore::new();
        store.add_bookmark("Rust Lang", "https://rust-lang.org", "toolbar", vec![]).unwrap();
        store.add_bookmark("Python", "https://python.org", "toolbar", vec![]).unwrap();
        let results = store.search("rust");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "Rust Lang");
    }

    #[test]
    fn test_delete_bookmark() {
        let mut store = BookmarkStore::new();
        let id = store.add_bookmark("Test", "https://test.com", "toolbar", vec![]).unwrap();
        store.delete(&id).unwrap();
        assert!(store.get(&id).is_none());
    }

    #[test]
    fn test_export_html() {
        let mut store = BookmarkStore::new();
        store.add_bookmark("Rust", "https://rust-lang.org", "toolbar", vec![]).unwrap();
        let html = store.export_html();
        assert!(html.contains("https://rust-lang.org"));
        assert!(html.contains("Rust"));
    }
}
