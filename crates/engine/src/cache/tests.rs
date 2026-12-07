use std::path::PathBuf;
use std::sync::Arc;

use rayon::prelude::*;

use super::ktri::{self, FillInput};
use super::{Cache, CacheError, Key, Kind};
use crate::geom::shape_poly_set::{ShapePolySet, Tri, TriangulatedPolygon};
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::V2;
use crate::pcb::connectivity::algo::cache_zone_triangulations_with;

static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> (Cache, Scratch) {
    let dir = std::env::temp_dir().join(format!("kelvin-cache-tests-{}-{name}-{}", std::process::id(), COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch folder is made");
    (Cache::at(&dir), Scratch(dir))
}

fn key_of(seed: u64) -> Key {
    Key::builder(Kind::ZoneTriangulation).number(seed).finish()
}

fn entry_file(cache: &Cache, key: &Key) -> PathBuf {
    let hex: String = key.0.iter().map(|byte| format!("{byte:02x}")).collect();
    cache.dir().join("ktri").join(&hex[..2]).join(format!("{hex}.ktri"))
}

fn square(side: i32, offset: i32) -> Vec<V2> {
    vec![V2 { x: offset, y: offset }, V2 { x: offset + side, y: offset }, V2 { x: offset + side, y: offset + side }, V2 { x: offset, y: offset + side }]
}

fn triangulated(rings: &[Vec<V2>]) -> Arc<ShapePolySet> {
    let mut poly = ShapePolySet::new();
    for ring in rings {
        let mut chain = ShapeLineChain::from_points(ring, true);
        chain.set_closed(true);
        poly.add_outline(&chain);
    }
    poly.cache_triangulation(true, false);
    assert!(poly.is_triangulation_up_to_date());
    Arc::new(poly)
}

fn digest(poly: &ShapePolySet) -> String {
    (0..poly.triangulated_poly_count()).map(|index| format!("{:?}", poly.triangulated_polygon(index as i32))).collect::<Vec<_>>().join("\n")
}

fn payload_of_two_fills() -> (Vec<u8>, Vec<Arc<ShapePolySet>>) {
    let fills = vec![triangulated(&[square(1_000_000, 0), square(500_000, 3_000_000)]), triangulated(&[square(2_000_000, 10)])];
    (ktri::encode(&fills.iter().cloned().map(Some).collect::<Vec<_>>()), fills)
}

#[test]
fn an_entry_that_was_put_is_got_back_and_an_absent_one_says_so() {
    let (cache, _scratch) = scratch("round");
    let key = key_of(1);
    assert_eq!(cache.get(Kind::ZoneTriangulation, &key).err(), Some(CacheError::Absent));
    cache.put(Kind::ZoneTriangulation, &key, b"payload bytes");
    assert_eq!(cache.get(Kind::ZoneTriangulation, &key).expect("the entry is there").payload(), b"payload bytes");
}

#[test]
fn an_entry_cut_at_every_length_and_flipped_at_every_place_is_refused_without_a_panic() {
    let (cache, _scratch) = scratch("damage");
    let key = key_of(2);
    let payload: Vec<u8> = (0..300u32).map(|n| (n * 7) as u8).collect();
    cache.put(Kind::ZoneTriangulation, &key, &payload);
    let path = entry_file(&cache, &key);
    let original = std::fs::read(&path).expect("the entry is written");
    for length in 0..original.len() {
        std::fs::write(&path, &original[..length]).expect("the cut file is written");
        assert!(cache.get(Kind::ZoneTriangulation, &key).is_err(), "cut at {length}");
    }
    for place in 0..original.len() {
        let mut flipped = original.clone();
        flipped[place] ^= 0x01;
        std::fs::write(&path, &flipped).expect("the flipped file is written");
        assert!(matches!(cache.get(Kind::ZoneTriangulation, &key), Err(CacheError::Damaged(_))), "flip at {place}");
    }
    let mut longer = original.clone();
    longer.push(0);
    std::fs::write(&path, &longer).expect("the longer file is written");
    assert!(cache.get(Kind::ZoneTriangulation, &key).is_err());
}

#[test]
fn a_damaged_entry_is_removed_so_that_the_next_run_rewrites_it() {
    let (cache, _scratch) = scratch("removed");
    let key = key_of(3);
    cache.put(Kind::ZoneTriangulation, &key, b"abc");
    let path = entry_file(&cache, &key);
    std::fs::write(&path, b"not an entry").expect("the file is damaged");
    assert!(cache.get(Kind::ZoneTriangulation, &key).is_err());
    assert!(!path.exists());
}

#[test]
fn a_file_with_a_valid_header_and_checksum_under_the_name_of_another_key_is_refused() {
    let (cache, _scratch) = scratch("name");
    let (first, second) = (key_of(4), key_of(5));
    let (payload, _) = payload_of_two_fills();
    cache.put(Kind::ZoneTriangulation, &first, &payload);
    let target = entry_file(&cache, &second);
    std::fs::create_dir_all(target.parent().expect("a folder")).expect("the folder is made");
    std::fs::copy(entry_file(&cache, &first), &target).expect("the file is copied");
    assert_eq!(cache.get(Kind::ZoneTriangulation, &second).err(), Some(CacheError::Damaged("key of another input")));
}

#[test]
fn the_triangles_of_a_fill_come_back_equal() {
    let (payload, fills) = payload_of_two_fills();
    let decoded = ktri::decode(&payload, &[2, 1]).expect("the payload decodes");
    for (decoded, fill) in decoded.into_iter().zip(&fills) {
        let mut poly = ShapePolySet::new();
        poly.install_triangulation(decoded.expect("the fill is stored"));
        assert_eq!(digest(&poly), digest(fill));
    }
}

#[test]
fn the_key_moves_with_every_vertex_zone_layer_and_ring_boundary() {
    let ring = square(1000, 0);
    let base = ktri::key(&[FillInput { zone: 0, layer: 0, rings: vec![(&ring, true)] }]);
    assert_eq!(base, ktri::key(&[FillInput { zone: 0, layer: 0, rings: vec![(&ring, true)] }]));
    for k in 0..ring.len() {
        for axis in 0..2 {
            let mut moved = ring.clone();
            if axis == 0 { moved[k].x += 1 } else { moved[k].y += 1 }
            assert_ne!(base, ktri::key(&[FillInput { zone: 0, layer: 0, rings: vec![(&moved, true)] }]), "vertex {k} axis {axis}");
        }
    }
    assert_ne!(base, ktri::key(&[FillInput { zone: 1, layer: 0, rings: vec![(&ring, true)] }]));
    assert_ne!(base, ktri::key(&[FillInput { zone: 0, layer: 1, rings: vec![(&ring, true)] }]));
    let (left, right) = ring.split_at(2);
    assert_ne!(base, ktri::key(&[FillInput { zone: 0, layer: 0, rings: vec![(left, true), (right, true)] }]));
    assert_ne!(base, ktri::key(&[FillInput { zone: 0, layer: 0, rings: vec![(&ring, false)] }]), "the closed flag");
    assert_ne!(base, Key::builder(Kind::ZoneTriangulation).finish());
}

#[test]
fn a_fill_that_was_never_triangulated_comes_back_as_not_stored() {
    let fills = vec![None, Some(triangulated(&[square(1000, 0)]))];
    let decoded = ktri::decode(&ktri::encode(&fills), &[0, 1]).expect("the payload decodes");
    assert!(decoded[0].is_none() && decoded[1].is_some());
}

#[test]
fn fifty_thousand_random_damages_of_a_payload_are_refused_or_decode_to_valid_indices_without_a_panic() {
    let (payload, _) = payload_of_two_fills();
    let counts = [2usize, 1];
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let damages: Vec<(u64, u64, u64)> = (0..50_000).map(|_| (next(), next(), next())).collect();
    let refused = damages
        .par_iter()
        .map(|&(kind, place, value)| {
            let mut damaged = payload.clone();
            let place = place as usize % damaged.len();
            match kind % 4 {
                0 => damaged[place] = value as u8,
                1 => damaged.truncate(place),
                2 => {
                    let end = (place + 4).min(damaged.len());
                    damaged[place..end].copy_from_slice(&u32::MAX.to_le_bytes()[..end - place]);
                }
                _ => damaged.extend_from_slice(&value.to_le_bytes()),
            }
            match ktri::decode(&damaged, &counts) {
                Err(_) => 1usize,
                Ok(fills) => {
                    for polygons in fills.into_iter().flatten() {
                        for polygon in polygons {
                            assert!(polygon.triangles().iter().all(|tri| [tri.a, tri.b, tri.c].iter().all(|&index| index >= 0 && (index as usize) < polygon.vertices().len())));
                        }
                    }
                    0
                }
            }
        })
        .sum::<usize>();
    assert!(refused > 10_000, "only {refused} of 50,000 damages were refused");
}

#[test]
fn a_checksummed_payload_with_a_triangle_outside_its_vertices_or_a_source_outside_the_fill_is_refused() {
    let mut polygon = TriangulatedPolygon::new(0);
    polygon.set_vertices(&square(10, 0));
    polygon.set_triangles(&[Tri { a: 0, b: 1, c: 4 }]);
    let mut poly = ShapePolySet::new();
    poly.install_triangulation(vec![polygon]);
    let payload = ktri::encode(&[Some(Arc::new(poly))]);
    assert_eq!(ktri::decode(&payload, &[1]).err(), Some(CacheError::Damaged("triangle outside its vertices")));
    let mut polygon = TriangulatedPolygon::new(3);
    polygon.set_vertices(&square(10, 0));
    polygon.set_triangles(&[Tri { a: 0, b: 1, c: 2 }]);
    let mut poly = ShapePolySet::new();
    poly.install_triangulation(vec![polygon]);
    let payload = ktri::encode(&[Some(Arc::new(poly))]);
    assert_eq!(ktri::decode(&payload, &[1]).err(), Some(CacheError::Damaged("source outline outside the fill")));
}

#[test]
fn a_claimed_count_larger_than_the_file_allocates_nothing() {
    let mut payload = Vec::new();
    payload.extend_from_slice(&1u32.to_le_bytes());
    payload.extend_from_slice(&0u32.to_le_bytes());
    let mut block = Vec::new();
    block.extend_from_slice(&1u32.to_le_bytes());
    block.extend_from_slice(&0i32.to_le_bytes());
    block.extend_from_slice(&u32::MAX.to_le_bytes());
    block.extend_from_slice(&u32::MAX.to_le_bytes());
    payload.extend_from_slice(&(block.len() as u64).to_le_bytes());
    payload.extend_from_slice(&block);
    assert!(ktri::decode(&payload, &[1]).is_err());
    let mut huge = payload.clone();
    huge[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(ktri::decode(&huge, &[1]).is_err());
}

#[test]
fn two_writers_of_the_same_key_leave_one_good_entry_and_no_temporary_file() {
    let (cache, _scratch) = scratch("race");
    let key = key_of(6);
    let (payload, _) = payload_of_two_fills();
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                for _ in 0..20 {
                    cache.put(Kind::ZoneTriangulation, &key, &payload);
                    assert!(cache.get(Kind::ZoneTriangulation, &key).is_ok_and(|entry| entry.payload() == &payload[..]));
                }
            });
        }
    });
    assert_eq!(cache.get(Kind::ZoneTriangulation, &key).expect("one entry stands").payload(), &payload[..]);
    let folder = entry_file(&cache, &key).parent().expect("a folder").to_path_buf();
    let names: Vec<String> = std::fs::read_dir(folder).expect("the folder is read").flatten().map(|file| file.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
}

#[test]
fn a_write_onto_an_entry_that_another_process_holds_open_fails_quietly_and_leaves_no_temporary_file() {
    let (cache, _scratch) = scratch("held");
    let key = key_of(7);
    cache.put(Kind::ZoneTriangulation, &key, b"first");
    let held = std::fs::File::open(entry_file(&cache, &key)).expect("the entry is held open");
    cache.put(Kind::ZoneTriangulation, &key, b"second, longer than the first");
    let folder = entry_file(&cache, &key).parent().expect("a folder").to_path_buf();
    assert_eq!(std::fs::read_dir(&folder).expect("the folder is read").count(), 1);
    drop(held);
    assert!(cache.get(Kind::ZoneTriangulation, &key).is_ok());
}

#[test]
fn the_sweep_removes_the_oldest_entries_down_to_four_fifths_of_the_bound_and_old_temporary_files() {
    let (cache, _scratch) = scratch("sweep");
    let payload = vec![7u8; 1000];
    let size = (super::HEADER_BYTES + payload.len() + super::TRAILER_BYTES) as u64;
    let keys: Vec<Key> = (10..20).map(key_of).collect();
    for (age, key) in keys.iter().enumerate() {
        cache.put(Kind::ZoneTriangulation, key, &payload);
        let file = std::fs::OpenOptions::new().write(true).open(entry_file(&cache, key)).expect("the entry opens");
        file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(1000 - age as u64 * 10)).expect("the time is set");
    }
    let folder = entry_file(&cache, &keys[0]).parent().expect("a folder").to_path_buf();
    let stray = folder.join("tmp-0000000000000001");
    std::fs::write(&stray, b"half").expect("the stray file is written");
    std::fs::OpenOptions::new().write(true).open(&stray).expect("opens").set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3600)).expect("the time is set");
    let fresh = folder.join("tmp-0000000000000002");
    std::fs::write(&fresh, b"half").expect("the fresh file is written");
    cache.sweep(size * 10);
    assert!(keys.iter().all(|key| entry_file(&cache, key).exists()));
    assert!(!stray.exists() && fresh.exists());
    cache.sweep(size * 5);
    let kept: Vec<bool> = keys.iter().map(|key| entry_file(&cache, key).exists()).collect();
    assert_eq!(kept, [vec![false; 6], vec![true; 4]].concat());
}

fn corpus_boards() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for folder in std::fs::read_dir(crate::test_ref::reference("kicad/demos")).expect("the demos are read").flatten() {
        for file in std::fs::read_dir(folder.path()).into_iter().flatten().flatten() {
            if file.path().extension().is_some_and(|extension| extension == "kicad_pcb") {
                paths.push(file.path());
            }
        }
    }
    for file in std::fs::read_dir(crate::test_ref::reference("kicad/qa/data/pcbnew")).expect("the qa boards are read").flatten() {
        if file.path().extension().is_some_and(|extension| extension == "kicad_pcb") {
            paths.push(file.path());
        }
    }
    paths.sort();
    paths
}

fn board_digest(board: &crate::pcb::board::Board) -> Vec<String> {
    board.zone_triangulations.entries().into_iter().map(|(job, source, poly)| format!("{job:?} {source:?} {}", digest(&poly))).collect()
}

#[test]
fn a_warm_open_installs_the_same_triangulations_as_a_cold_open_on_every_corpus_board_with_zones() {
    let (cache, _scratch) = scratch("corpus");
    let (mut with_zones, mut hits) = (0, 0);
    for path in corpus_boards() {
        let text = String::from_utf8_lossy(&std::fs::read(&path).expect("the board is read")).into_owned();
        let Ok(cold) = crate::pcb::parse_board(&text) else { continue };
        cache_zone_triangulations_with(&cold, Some(cache.clone()));
        let cold_digest = board_digest(&cold);
        if cold_digest.is_empty() {
            continue;
        }
        with_zones += 1;
        ktri::finish_writes();
        let warm = crate::pcb::parse_board(&text).expect("the board parses again");
        let before = ktri::loads_on_this_thread();
        cache_zone_triangulations_with(&warm, Some(cache.clone()));
        hits += ktri::loads_on_this_thread() - before;
        assert_eq!(cold_digest, board_digest(&warm), "{}", path.display());
    }
    println!("cache corpus: {with_zones} boards with zones, {hits} warm loads");
    assert!(with_zones >= 10 && hits >= 10, "{with_zones} boards with zones, {hits} warm loads");
}

#[test]
fn a_cache_folder_that_cannot_be_written_changes_nothing() {
    let (blocked, _scratch) = scratch("blocked");
    let file = blocked.dir().join("a file where the folder should be");
    std::fs::write(&file, b"x").expect("the blocking file is written");
    let cache = Cache::at(&file);
    let key = key_of(8);
    cache.put(Kind::ZoneTriangulation, &key, b"payload");
    cache.sweep(0);
    assert!(cache.get(Kind::ZoneTriangulation, &key).is_err());
    ktri::store(cache.clone(), key, vec![Some(triangulated(&[square(1000, 0)]))]);
    ktri::finish_writes();
    assert_eq!(std::fs::read(&file).expect("the blocking file is still there"), b"x");
}

fn appears(file: &std::path::Path) -> bool {
    (0..500).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(10));
        file.exists()
    })
}

#[test]
fn held_writes_wait_for_the_release_and_later_ones_are_written_at_once() {
    static WRITER: ktri::Writer = ktri::Writer::new();
    let (cache, _scratch) = scratch("held-writes");
    let fills = || vec![Some(triangulated(&[square(1000, 0)]))];
    let (first, second) = (key_of(20), key_of(21));
    WRITER.hold();
    WRITER.store(cache.clone(), first, fills());
    assert_eq!(WRITER.waiting(), 1);
    assert!(!entry_file(&cache, &first).exists());
    WRITER.release();
    assert!(appears(&entry_file(&cache, &first)));
    WRITER.store(cache.clone(), second, fills());
    assert!(appears(&entry_file(&cache, &second)), "no call drains the queue after the release");
    assert_eq!(WRITER.waiting(), 0);
}

#[test]
fn finishing_writes_everything_that_still_waits() {
    static WRITER: ktri::Writer = ktri::Writer::new();
    let (cache, _scratch) = scratch("finish");
    WRITER.hold();
    let keys: Vec<Key> = (30..50).map(key_of).collect();
    for &key in &keys {
        WRITER.store(cache.clone(), key, vec![Some(triangulated(&[square(1000, 0)]))]);
    }
    WRITER.finish();
    assert_eq!(WRITER.waiting(), 0);
    assert!(keys.iter().all(|key| entry_file(&cache, key).exists()));
}

#[test]
fn the_sweep_touches_only_files_that_it_named_itself() {
    let (home, _scratch) = scratch("not-a-cache");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    let hex = "a".repeat(64);
    let kept = [
        "Documents/work/tmp-design-notes.txt".to_owned(),
        "Documents/work/motor.kicad_pcb".to_owned(),
        "ktri/work/tmp-0000000000000001".to_owned(),
        "ktri/ab/notes.txt".to_owned(),
        "ktri/ab/tmp-design-notes.txt".to_owned(),
        format!("ktri/ab/{hex}.kicad_pcb"),
        format!("other/ab/{hex}.ktri"),
    ];
    for name in &kept {
        let path = home.dir().join(name);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder is made");
        let file = std::fs::File::create(&path).expect("the file is made");
        file.set_len(1 << 20).expect("the length is set");
        file.set_modified(old).expect("the time is set");
    }
    home.sweep(0);
    for name in &kept {
        assert!(home.dir().join(name).exists(), "{name} was removed");
    }
}

#[cfg(unix)]
#[test]
fn the_sweep_does_not_leave_the_cache_through_a_link() {
    let (root, _scratch) = scratch("links");
    let outside = root.dir().join("outside");
    std::fs::create_dir_all(outside.join("ab")).expect("the folder is made");
    let name = format!("{}.ktri", "b".repeat(64));
    for folder in [outside.clone(), outside.join("ab")] {
        std::fs::write(folder.join(&name), b"precious").expect("the file is written");
    }
    std::fs::create_dir_all(root.dir().join("first/ktri")).expect("the folder is made");
    std::os::unix::fs::symlink(&outside, root.dir().join("first/ktri/cd")).expect("the shard link is made");
    std::fs::create_dir_all(root.dir().join("second")).expect("the folder is made");
    std::os::unix::fs::symlink(&outside, root.dir().join("second/ktri")).expect("the kind link is made");
    Cache::at(root.dir().join("first")).sweep(0);
    Cache::at(root.dir().join("second")).sweep(0);
    assert!(outside.join(&name).exists() && outside.join("ab").join(&name).exists());
}

#[cfg(unix)]
#[test]
fn a_pipe_where_an_entry_should_be_is_refused_without_waiting_for_a_writer() {
    let (cache, _scratch) = scratch("pipe");
    let key = key_of(60);
    let path = entry_file(&cache, &key);
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder is made");
    assert!(std::process::Command::new("mkfifo").arg(&path).status().expect("mkfifo runs").success());
    let (send, receive) = std::sync::mpsc::channel();
    let reader = cache.clone();
    std::thread::spawn(move || send.send(reader.get(Kind::ZoneTriangulation, &key).err()));
    assert_eq!(receive.recv_timeout(std::time::Duration::from_secs(5)), Ok(Some(CacheError::Unreadable)));
}

#[test]
fn load_refuses_a_checksummed_entry_whose_triangle_lies_past_its_vertices_and_removes_it() {
    let (cache, _scratch) = scratch("indices");
    let key = key_of(61);
    let mut polygon = TriangulatedPolygon::new(0);
    polygon.set_vertices(&square(10, 0));
    polygon.set_triangles(&[Tri { a: 0, b: 1, c: 4 }]);
    let mut poly = ShapePolySet::new();
    poly.install_triangulation(vec![polygon]);
    cache.put(Kind::ZoneTriangulation, &key, &ktri::encode(&[Some(Arc::new(poly))]));
    assert!(cache.get(Kind::ZoneTriangulation, &key).is_ok(), "the envelope is sound");
    assert_eq!(ktri::load(&cache, &key, &[1]).err(), Some(CacheError::Damaged("triangle outside its vertices")));
    assert!(!entry_file(&cache, &key).exists());
}
