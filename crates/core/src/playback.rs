use crate::db::LibraryTrack;
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            RepeatMode::Off => "off",
            RepeatMode::All => "all",
            RepeatMode::One => "one",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "all" => RepeatMode::All,
            "one" => RepeatMode::One,
            _ => RepeatMode::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplayGainMode {
    Off,
    Track,
    Album,
}

impl ReplayGainMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ReplayGainMode::Off => "off",
            ReplayGainMode::Track => "track",
            ReplayGainMode::Album => "album",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "track" => ReplayGainMode::Track,
            "album" => ReplayGainMode::Album,
            _ => ReplayGainMode::Off,
        }
    }
}

pub fn select_replaygain(track: &LibraryTrack, mode: ReplayGainMode) -> (f32, Option<f32>) {
    match mode {
        ReplayGainMode::Off => (0.0, None),
        ReplayGainMode::Track => {
            let db = track
                .replaygain_track_db
                .or(track.replaygain_album_db)
                .unwrap_or(0.0) as f32;
            let peak = track
                .replaygain_track_peak
                .or(track.replaygain_album_peak)
                .map(|p| p as f32);
            (db, peak)
        }
        ReplayGainMode::Album => {
            let db = track
                .replaygain_album_db
                .or(track.replaygain_track_db)
                .unwrap_or(0.0) as f32;
            let peak = track
                .replaygain_album_peak
                .or(track.replaygain_track_peak)
                .map(|p| p as f32);
            (db, peak)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueSnapshot {
    pub items: Vec<LibraryTrack>,
    pub active_order: Vec<usize>,
    pub cursor: Option<usize>,
    pub current_track: Option<LibraryTrack>,
    pub shuffle_enabled: bool,
    pub repeat_mode: RepeatMode,
    pub queue_source: Option<String>,
    pub mix_start_index: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct QueueManager {
    pub items: Vec<LibraryTrack>,
    pub shuffle_order: Vec<usize>,
    pub cursor: Option<usize>,
    pub shuffle_enabled: bool,
    pub repeat_mode: RepeatMode,
    pub queue_source: Option<String>,
    pub play_next_tail: Option<usize>,
    pub mix_start_index: Option<usize>,
}

impl Default for QueueManager {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            shuffle_order: Vec::new(),
            cursor: None,
            shuffle_enabled: false,
            repeat_mode: RepeatMode::Off,
            queue_source: None,
            play_next_tail: None,
            mix_start_index: None,
        }
    }
}

fn shuffle_indices(indices: &mut [usize], seed: u64) {
    if indices.len() <= 1 {
        return;
    }
    let mut state = if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed };
    for i in (1..indices.len()).rev() {
        // xorshift64*
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let r = state.wrapping_mul(0x2545_f491_4f6c_dd1d);
        let j = (r as usize) % (i + 1);
        indices.swap(i, j);
    }
}

fn runtime_seed(len: usize) -> u64 {
    let mut h = DefaultHasher::new();
    len.hash(&mut h);
    if let Ok(d) = SystemTime::now().duration_since(UNIX_EPOCH) {
        d.as_nanos().hash(&mut h);
    }
    h.finish()
}

impl QueueManager {
    pub fn active_order(&self) -> Vec<usize> {
        if self.shuffle_enabled && self.shuffle_order.len() == self.items.len() {
            self.shuffle_order.clone()
        } else {
            (0..self.items.len()).collect()
        }
    }

    pub fn current_raw_index(&self) -> Option<usize> {
        let cur = self.cursor?;
        if self.shuffle_enabled && self.shuffle_order.len() == self.items.len() {
            self.shuffle_order.get(cur).copied()
        } else if cur < self.items.len() {
            Some(cur)
        } else {
            None
        }
    }

    pub fn current_track(&self) -> Option<&LibraryTrack> {
        let idx = self.current_raw_index()?;
        self.items.get(idx)
    }

    pub fn snapshot(&self) -> QueueSnapshot {
        QueueSnapshot {
            items: self.items.clone(),
            active_order: self.active_order(),
            cursor: self.cursor,
            current_track: self.current_track().cloned(),
            shuffle_enabled: self.shuffle_enabled,
            repeat_mode: self.repeat_mode,
            queue_source: self.queue_source.clone(),
            mix_start_index: self.mix_start_index,
        }
    }

    pub fn set_queue(
        &mut self,
        tracks: Vec<LibraryTrack>,
        start_raw_index: usize,
        source: Option<String>,
        force_shuffle: Option<bool>,
    ) -> Option<LibraryTrack> {
        self.items = tracks;
        self.queue_source = source;
        self.play_next_tail = None;
        self.mix_start_index = None;
        if let Some(shuf) = force_shuffle {
            self.shuffle_enabled = shuf;
        }

        if self.items.is_empty() {
            self.shuffle_order.clear();
            self.cursor = None;
            return None;
        }

        let start = start_raw_index.min(self.items.len() - 1);
        if self.shuffle_enabled {
            if force_shuffle == Some(true) {
                let mut order: Vec<usize> = (0..self.items.len()).collect();
                shuffle_indices(&mut order, runtime_seed(self.items.len()));
                self.shuffle_order = order;
                self.cursor = Some(0);
            } else {
                let mut rest: Vec<usize> = (0..self.items.len()).filter(|&i| i != start).collect();
                shuffle_indices(&mut rest, runtime_seed(self.items.len()));
                let mut order = Vec::with_capacity(self.items.len());
                order.push(start);
                order.extend(rest);
                self.shuffle_order = order;
                self.cursor = Some(0);
            }
        } else {
            self.shuffle_order.clear();
            self.cursor = Some(start);
        }

        self.current_track().cloned()
    }

    pub fn set_shuffle(&mut self, enabled: bool) {
        if self.shuffle_enabled == enabled {
            return;
        }
        let current_raw = self.current_raw_index();
        self.shuffle_enabled = enabled;
        self.play_next_tail = None;
        self.mix_start_index = None;

        if self.items.is_empty() {
            self.shuffle_order.clear();
            self.cursor = None;
            return;
        }

        if enabled {
            let mut order = Vec::with_capacity(self.items.len());
            if let Some(raw) = current_raw {
                order.push(raw);
                let mut rest: Vec<usize> = (0..self.items.len()).filter(|&i| i != raw).collect();
                shuffle_indices(&mut rest, runtime_seed(self.items.len()));
                order.extend(rest);
                self.cursor = Some(0);
            } else {
                order.extend(0..self.items.len());
                shuffle_indices(&mut order, runtime_seed(self.items.len()));
                self.cursor = Some(0);
            }
            self.shuffle_order = order;
        } else {
            self.shuffle_order.clear();
            self.cursor = current_raw;
        }
    }

    pub fn set_repeat(&mut self, mode: RepeatMode) {
        self.repeat_mode = mode;
    }

    pub fn play_next(&mut self, track: LibraryTrack) {
        if self.items.is_empty() || self.cursor.is_none() {
            self.set_queue(vec![track], 0, self.queue_source.clone(), None);
            return;
        }

        let cur = self.cursor.unwrap_or(0);
        let len = self.items.len();
        let insert_pos = match self.play_next_tail {
            Some(tail) if tail >= cur && tail < len => (tail + 1).min(len),
            _ => (cur + 1).min(len),
        };

        if self.shuffle_enabled && self.shuffle_order.len() == len {
            let new_raw = self.items.len();
            self.items.push(track);
            self.shuffle_order.insert(insert_pos, new_raw);
        } else {
            self.items.insert(insert_pos, track);
        }

        self.play_next_tail = Some(insert_pos);
        if let Some(m) = self.mix_start_index {
            if insert_pos <= m {
                self.mix_start_index = Some(m + 1);
            }
        }
    }

    pub fn add_to_queue(&mut self, track: LibraryTrack) {
        if self.items.is_empty() {
            self.set_queue(vec![track], 0, self.queue_source.clone(), None);
            return;
        }
        let new_raw = self.items.len();
        self.items.push(track);
        if self.shuffle_enabled {
            self.shuffle_order.push(new_raw);
        }
    }

    pub fn append_mix_tracks(&mut self, tracks: Vec<LibraryTrack>) {
        if tracks.is_empty() {
            return;
        }
        if self.mix_start_index.is_none() {
            self.mix_start_index = Some(self.items.len());
        }
        for track in tracks {
            let new_raw = self.items.len();
            self.items.push(track);
            if self.shuffle_enabled && self.shuffle_order.len() == new_raw {
                self.shuffle_order.push(new_raw);
            }
        }
    }

    pub fn jump_to_active(&mut self, active_pos: usize) -> Option<LibraryTrack> {
        let len = self.items.len();
        if active_pos >= len {
            return None;
        }
        self.cursor = Some(active_pos);
        self.play_next_tail = None;
        self.current_track().cloned()
    }

    pub fn remove_active(&mut self, active_pos: usize) {
        let order = self.active_order();
        let Some(&raw_idx) = order.get(active_pos) else {
            return;
        };
        self.items.remove(raw_idx);

        if self.shuffle_enabled {
            self.shuffle_order.remove(active_pos);
            for idx in &mut self.shuffle_order {
                if *idx > raw_idx {
                    *idx -= 1;
                }
            }
        }

        if self.items.is_empty() {
            self.cursor = None;
            self.shuffle_order.clear();
            self.play_next_tail = None;
            self.mix_start_index = None;
            return;
        }

        if let Some(cur) = self.cursor {
            if active_pos < cur {
                self.cursor = Some(cur - 1);
            } else if active_pos == cur && cur >= self.items.len() {
                self.cursor = Some(self.items.len() - 1);
            }
        }

        if let Some(tail) = self.play_next_tail {
            if active_pos == tail {
                self.play_next_tail = if tail > self.cursor.unwrap_or(0) {
                    Some(tail - 1)
                } else {
                    None
                };
            } else if active_pos < tail {
                self.play_next_tail = Some(tail.saturating_sub(1));
            }
        }

        if let Some(m) = self.mix_start_index {
            if active_pos < m {
                self.mix_start_index = Some(m.saturating_sub(1));
            } else if m >= self.items.len() {
                self.mix_start_index = None;
            }
        }
    }

    pub fn move_active(&mut self, from_pos: usize, to_pos: usize) {
        let len = self.items.len();
        if from_pos >= len || to_pos >= len || from_pos == to_pos {
            return;
        }
        let cur_raw = self.current_raw_index();

        if self.shuffle_enabled && self.shuffle_order.len() == len {
            let moved = self.shuffle_order.remove(from_pos);
            self.shuffle_order.insert(to_pos, moved);
            if let Some(raw) = cur_raw {
                self.cursor = self.shuffle_order.iter().position(|&x| x == raw);
            }
        } else {
            let moved = self.items.remove(from_pos);
            self.items.insert(to_pos, moved);
            if let Some(cur) = self.cursor {
                self.cursor = Some(if cur == from_pos {
                    to_pos
                } else if from_pos < cur && cur <= to_pos {
                    cur - 1
                } else if to_pos <= cur && cur < from_pos {
                    cur + 1
                } else {
                    cur
                });
            }
        }

        if let Some(tail) = self.play_next_tail {
            self.play_next_tail = Some(if tail == from_pos {
                to_pos
            } else if from_pos < tail && tail <= to_pos {
                tail - 1
            } else if to_pos <= tail && tail < from_pos {
                tail + 1
            } else {
                tail
            });
        }

        if let Some(m) = self.mix_start_index {
            self.mix_start_index = Some(if m == from_pos {
                to_pos
            } else if from_pos < m && m <= to_pos {
                m - 1
            } else if to_pos <= m && m < from_pos {
                m + 1
            } else {
                m
            });
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.shuffle_order.clear();
        self.cursor = None;
        self.play_next_tail = None;
        self.mix_start_index = None;
    }

    pub fn peek_next(&self) -> Option<LibraryTrack> {
        if self.items.is_empty() {
            return None;
        }
        if self.repeat_mode == RepeatMode::One {
            return self.current_track().cloned();
        }
        let cur = self.cursor.unwrap_or(0);
        if cur + 1 < self.items.len() {
            let order = self.active_order();
            let raw_idx = order.get(cur + 1).copied()?;
            self.items.get(raw_idx).cloned()
        } else if self.repeat_mode == RepeatMode::All {
            let order = self.active_order();
            let raw_idx = order.first().copied()?;
            self.items.get(raw_idx).cloned()
        } else {
            None
        }
    }

    pub fn advance(&mut self, auto_advance: bool) -> Option<LibraryTrack> {
        if self.items.is_empty() {
            return None;
        }
        if auto_advance && self.repeat_mode == RepeatMode::One {
            return self.current_track().cloned();
        }
        let cur = self.cursor.unwrap_or(0);
        if cur + 1 < self.items.len() {
            let next_cur = cur + 1;
            self.cursor = Some(next_cur);
            if let Some(tail) = self.play_next_tail {
                if next_cur >= tail {
                    self.play_next_tail = None;
                }
            }
            self.current_track().cloned()
        } else if self.repeat_mode == RepeatMode::All {
            self.cursor = Some(0);
            self.play_next_tail = None;
            self.current_track().cloned()
        } else {
            None
        }
    }

    pub fn previous(&mut self) -> Option<LibraryTrack> {
        if self.items.is_empty() {
            return None;
        }
        self.play_next_tail = None;
        let cur = self.cursor.unwrap_or(0);
        if cur > 0 {
            self.cursor = Some(cur - 1);
        } else if self.repeat_mode == RepeatMode::All {
            self.cursor = Some(self.items.len() - 1);
        } else {
            self.cursor = Some(0);
        }
        self.current_track().cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_track(id: i64, title: &str) -> LibraryTrack {
        LibraryTrack {
            id,
            album_id: 1,
            artist_id: 1,
            path: format!("C:\\music\\{title}.flac"),
            title: title.to_string(),
            artist: "Artist".into(),
            album: "Album".into(),
            genre: None,
            codec: "FLAC".into(),
            bitrate_kbps: None,
            sample_rate: Some(44100),
            channels: Some(2),
            track_number: Some(id as u32),
            disc_number: Some(1),
            duration_ms: 180_000,
            cover_hash: None,
            play_count: 0,
            is_favourite: false,
            replaygain_track_db: None,
            replaygain_track_peak: None,
            replaygain_album_db: None,
            replaygain_album_peak: None,
            source_kind: "local".into(),
            remote_id: None,
            cache_state: "local".into(),
        }
    }

    #[test]
    fn queue_shuffle_play_next_and_repeat_flow() {
        let mut q = QueueManager::default();
        let tracks = vec![
            fake_track(1, "One"),
            fake_track(2, "Two"),
            fake_track(3, "Three"),
        ];
        let first = q.set_queue(tracks, 1, Some("Album".into()), None).unwrap();
        assert_eq!(first.id, 2);

        // Shuffle keeps current track at cursor 0
        q.set_shuffle(true);
        assert_eq!(q.current_track().unwrap().id, 2);
        assert_eq!(q.cursor, Some(0));

        // Play Next inserts right after cursor 0
        q.play_next(fake_track(4, "Four"));
        assert_eq!(q.peek_next().unwrap().id, 4);
        let next = q.advance(false).unwrap();
        assert_eq!(next.id, 4);

        // Repeat One stays on same track on auto-advance and peek_next
        q.set_repeat(RepeatMode::One);
        assert_eq!(q.peek_next().unwrap().id, 4);
        assert_eq!(q.advance(true).unwrap().id, 4);

        // Unshuffle preserves current track
        q.set_shuffle(false);
        assert_eq!(q.current_track().unwrap().id, 4);
    }

    #[test]
    fn play_next_preserves_fifo_order_and_mix_divider() {
        let mut q = QueueManager::default();
        let t1 = fake_track(1, "One");
        let t2 = fake_track(2, "Two");
        q.set_queue(vec![t1.clone(), t2], 0, Some("Lib".into()), None);

        // Consecutive Play Next calls queue A, B, C in order (not C, B, A)
        q.play_next(fake_track(10, "A"));
        q.play_next(fake_track(11, "B"));
        q.play_next(fake_track(12, "C"));
        assert_eq!(q.advance(false).unwrap().id, 10);
        assert_eq!(q.advance(false).unwrap().id, 11);
        assert_eq!(q.advance(false).unwrap().id, 12);
        assert_eq!(q.advance(false).unwrap().id, 2);

        // Same FIFO behavior while shuffled
        q.set_queue(vec![fake_track(1, "One"), fake_track(2, "Two")], 0, None, Some(true));
        let cur_id = q.current_track().unwrap().id;
        q.play_next(fake_track(20, "X"));
        q.play_next(fake_track(21, "Y"));
        assert_eq!(q.advance(false).unwrap().id, 20);
        assert_eq!(q.advance(false).unwrap().id, 21);
        assert_ne!(cur_id, 20);

        // Auto-Mix appends below mix_start_index
        let mut q2 = QueueManager::default();
        q2.set_queue(vec![t1.clone(), t1.clone()], 0, None, None);
        q2.append_mix_tracks(vec![fake_track(99, "MixTrack")]);
        assert_eq!(q2.mix_start_index, Some(2));
        q2.set_shuffle(true);
        q2.set_shuffle(false);
        assert_eq!(q2.current_track().unwrap().id, 1);
    }
}
