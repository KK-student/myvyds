use std::{
    collections::{HashMap, HashSet},
    ops::Index,
    u64,
};

use json_escape::escape_str;

use crate::file_handling::saveable::{Saveable, make_json_list_from_u64_list};

#[derive(Debug, Clone)]
pub struct Playlist {
    name: String,
    items: HashSet<u64>,
    public: bool,
}

impl Playlist {
    pub fn new(name: &str, items: HashSet<u64>, public: bool) -> Self {
        Self {
            name: name.to_string(),
            items,
            public,
        }
    }

    pub fn from_iterator<'b, C: Iterator<Item = &'b u64>>(
        name: &str,
        items: &mut C,
        length_opt: Option<usize>,
        public: bool,
    ) -> Self {
        let mut result = Self {
            name: name.to_string(),
            items: {
                if let Some(lu) = length_opt {
                    HashSet::with_capacity(lu)
                } else {
                    HashSet::new()
                }
            },
            public,
        };
        for video_id in items {
            result.items.insert(*video_id);
        }
        result
    }

    pub fn new_empty(name: &str, public: bool) -> Self {
        Self::new(name, HashSet::new(), public)
    }

    pub fn is_public(&self) -> bool {
        self.public
    }

    pub fn set_public(&mut self, public: bool) {
        self.public = public;
    }

    pub fn get_video_ids(&self) -> Vec<u64> {
        let mut result: Vec<u64> = Vec::new();
        for item in self.items.iter() {
            result.push(*item);
        }
        result
    }

    pub fn add_video_ids(&mut self, items: Vec<u64>) {
        for item in items {
            self.items.insert(item);
        }
    }

    pub fn add_video_id(&mut self, item: u64) {
        self.items.insert(item);
    }

    // pub fn find_item(&self, item: u64) -> isize {
    //     for (i, list_item) in self.items.iter().enumerate() {
    //         if *list_item == item {
    //             return i as isize;
    //         }
    //     }
    //     -1
    // }

    pub fn contains(&self, video_id: u64) -> bool {
        self.items.contains(&video_id)
    }

    pub fn remove_video_id(&mut self, video_id: u64) {
        self.items.remove(&video_id);
    }

    pub fn remove_all_videos(&mut self) {
        self.items = HashSet::new();
    }

    pub fn get_name(&self) -> &str {
        self.name.as_str()
    }

    pub fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }
}

impl Saveable for Playlist {
    fn to_json(&self, _pretty: bool) -> String {
        format!(
            "{{\"name\": \"{}\", \"video_ids\": {}, \"public\": {}}}",
            escape_str(self.get_name()),
            make_json_list_from_u64_list(&self.get_video_ids()),
            self.is_public()
        )
    }

    fn from_json_saveable(json_data: &serde_json::Value) -> Self
    where
        Self: std::marker::Sized,
    {
        let is_public: bool = json_data["public"].as_bool().unwrap();
        let mut video_ids: HashSet<u64> = HashSet::<u64>::new();
        for video_id_json in json_data["video_ids"].as_array().unwrap() {
            video_ids.insert(video_id_json.as_u64().unwrap());
        }

        // Self {
        //     name: json_data["name"].as_str().unwrap().to_string().as_str(),
        //     items: video_ids,
        //     public: is_public,
        // }
        Self::new(json_data["name"].as_str().unwrap(), video_ids, is_public)
    }
}

// impl Index<usize> for Playlist {
//     type Output = u64;

//     fn index(&self, index: usize) -> &Self::Output {
//         &self.items[index]
//     }
// }
