// Port of Microsoft STL stl/inc/algorithm and stl/inc/__msvc_heap_algorithms.hpp (std::sort).
// Microsoft STL is licensed under Apache-2.0 WITH LLVM-exception.
// KiCad's reference build uses MSVC, so the order of equal elements must follow MSVC's std::sort.

const ISORT_MAX: usize = 32;

pub fn sort_by<T: Clone>(v: &mut [T], mut less: impl FnMut(&T, &T) -> bool) {
    let n = v.len();
    sort_unchecked(v, 0, n, n as isize, &mut less);
}

pub fn stable_sort_by_less<T>(items: &mut [T], less: impl Fn(&T, &T) -> bool) {
    for i in 1..items.len() {
        let mut j = i;
        while j > 0 && less(&items[j], &items[j - 1]) {
            items.swap(j, j - 1);
            j -= 1;
        }
    }
}

pub fn sort<T: Clone + PartialOrd>(v: &mut [T]) {
    sort_by(v, |a, b| a < b);
}

fn insertion_sort<T: Clone>(v: &mut [T], first: usize, last: usize, less: &mut impl FnMut(&T, &T) -> bool) {
    if first == last {
        return;
    }
    let mut mid = first + 1;
    while mid != last {
        let mut hole = mid;
        let val = v[mid].clone();
        if less(&val, &v[first]) {
            v[first..=mid].rotate_right(1);
            v[first] = val;
        } else {
            let mut prev = hole - 1;
            while less(&val, &v[prev]) {
                v[hole] = v[prev].clone();
                hole = prev;
                prev -= 1;
            }
            v[hole] = val;
        }
        mid += 1;
    }
}

fn med3<T>(v: &mut [T], first: usize, mid: usize, last: usize, less: &mut impl FnMut(&T, &T) -> bool) {
    if less(&v[mid], &v[first]) {
        v.swap(mid, first);
    }
    if less(&v[last], &v[mid]) {
        v.swap(last, mid);
        if less(&v[mid], &v[first]) {
            v.swap(mid, first);
        }
    }
}

fn guess_median<T>(v: &mut [T], first: usize, mid: usize, last: usize, less: &mut impl FnMut(&T, &T) -> bool) {
    let count = last - first;
    if 40 < count {
        let step = (count + 1) >> 3;
        let two_step = step << 1;
        med3(v, first, first + step, first + two_step, less);
        med3(v, mid - step, mid, mid + step, less);
        med3(v, last - two_step, last - step, last, less);
        med3(v, first + step, mid, last - step, less);
    } else {
        med3(v, first, mid, last, less);
    }
}

fn partition_by_pivot<T>(
    v: &mut [T],
    first: usize,
    pfirst: usize,
    last: usize,
    less: &mut impl FnMut(&T, &T) -> bool,
) -> (usize, usize) {
    let mut pfirst = pfirst;
    let mut plast = pfirst + 1;
    while first < pfirst && !less(&v[pfirst - 1], &v[pfirst]) && !less(&v[pfirst], &v[pfirst - 1]) {
        pfirst -= 1;
    }
    while plast < last && !less(&v[plast], &v[pfirst]) && !less(&v[pfirst], &v[plast]) {
        plast += 1;
    }
    let mut gfirst = plast;
    let mut glast = pfirst;
    loop {
        while gfirst < last {
            if less(&v[pfirst], &v[gfirst]) {
            } else if less(&v[gfirst], &v[pfirst]) {
                break;
            } else if plast != gfirst {
                v.swap(plast, gfirst);
                plast += 1;
            } else {
                plast += 1;
            }
            gfirst += 1;
        }
        while first < glast {
            let glast_prev = glast - 1;
            if less(&v[glast_prev], &v[pfirst]) {
            } else if less(&v[pfirst], &v[glast_prev]) {
                break;
            } else {
                pfirst -= 1;
                if pfirst != glast_prev {
                    v.swap(pfirst, glast_prev);
                }
            }
            glast -= 1;
        }
        if glast == first && gfirst == last {
            return (pfirst, plast);
        }
        if glast == first {
            if plast != gfirst {
                v.swap(pfirst, plast);
            }
            plast += 1;
            v.swap(pfirst, gfirst);
            pfirst += 1;
            gfirst += 1;
        } else if gfirst == last {
            glast -= 1;
            pfirst -= 1;
            if glast != pfirst {
                v.swap(glast, pfirst);
            }
            plast -= 1;
            v.swap(pfirst, plast);
        } else {
            glast -= 1;
            v.swap(gfirst, glast);
            gfirst += 1;
        }
    }
}

fn push_heap_by_index<T: Clone>(
    v: &mut [T],
    first: usize,
    hole: usize,
    top: usize,
    val: T,
    less: &mut impl FnMut(&T, &T) -> bool,
) {
    let mut hole = hole;
    while top < hole {
        let idx = (hole - 1) >> 1;
        if !less(&v[first + idx], &val) {
            break;
        }
        v[first + hole] = v[first + idx].clone();
        hole = idx;
    }
    v[first + hole] = val;
}

fn pop_heap_hole_by_index<T: Clone>(
    v: &mut [T],
    first: usize,
    hole: usize,
    bottom: usize,
    val: T,
    less: &mut impl FnMut(&T, &T) -> bool,
) {
    let top = hole;
    let mut hole = hole;
    let mut idx = hole;
    let max_sequence_non_leaf = (bottom - 1) >> 1;
    while idx < max_sequence_non_leaf {
        idx = 2 * idx + 2;
        if less(&v[first + idx], &v[first + idx - 1]) {
            idx -= 1;
        }
        v[first + hole] = v[first + idx].clone();
        hole = idx;
    }
    if idx == max_sequence_non_leaf && bottom % 2 == 0 {
        v[first + hole] = v[first + bottom - 1].clone();
        hole = bottom - 1;
    }
    push_heap_by_index(v, first, hole, top, val, less);
}

fn make_heap<T: Clone>(v: &mut [T], first: usize, last: usize, less: &mut impl FnMut(&T, &T) -> bool) {
    let bottom = last - first;
    let mut hole = bottom >> 1;
    while hole > 0 {
        hole -= 1;
        let val = v[first + hole].clone();
        pop_heap_hole_by_index(v, first, hole, bottom, val, less);
    }
}

fn sort_heap<T: Clone>(v: &mut [T], first: usize, last: usize, less: &mut impl FnMut(&T, &T) -> bool) {
    let mut last = last;
    while last - first >= 2 {
        last -= 1;
        let val = v[last].clone();
        v[last] = v[first].clone();
        pop_heap_hole_by_index(v, first, 0, last - first, val, less);
    }
}

fn sort_unchecked<T: Clone>(
    v: &mut [T],
    first: usize,
    last: usize,
    ideal: isize,
    less: &mut impl FnMut(&T, &T) -> bool,
) {
    let mut first = first;
    let mut last = last;
    let mut ideal = ideal;
    loop {
        if last - first <= ISORT_MAX {
            insertion_sort(v, first, last, less);
            return;
        }
        if ideal <= 0 {
            make_heap(v, first, last, less);
            sort_heap(v, first, last, less);
            return;
        }
        let mid = first + ((last - first) >> 1);
        guess_median(v, first, mid, last - 1, less);
        let m = partition_by_pivot(v, first, mid, last, less);
        ideal = (ideal >> 1) + (ideal >> 2);
        if m.0 - first < last - m.1 {
            sort_unchecked(v, first, m.0, ideal, less);
            first = m.1;
        } else {
            sort_unchecked(v, m.1, last, ideal, less);
            last = m.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_and_matches_key_order() {
        let mut seed: u64 = 12345;
        for n in [0usize, 1, 2, 5, 31, 32, 33, 41, 100, 1000, 5000] {
            let mut v: Vec<(i32, usize)> = (0..n)
                .map(|i| {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    (((seed >> 33) % 17) as i32, i)
                })
                .collect();
            let mut keys: Vec<i32> = v.iter().map(|p| p.0).collect();
            sort_by(&mut v, |a, b| a.0 < b.0);
            keys.sort();
            assert_eq!(v.iter().map(|p| p.0).collect::<Vec<_>>(), keys);
            let mut ids: Vec<usize> = v.iter().map(|p| p.1).collect();
            ids.sort();
            assert_eq!(ids, (0..n).collect::<Vec<_>>());
        }
    }
}
