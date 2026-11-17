// Port of KiCad 10.0.8 common/string_utils.cpp (StrNumCmp), with the ordered-set behaviour of the writer's std::set.

/// Sorts by a "less than" predicate that need not be a total order; equal items keep their order.
pub fn stable_sort_by_less<T>(items: &mut Vec<T>, less: &impl Fn(&T, &T) -> bool) {
    if items.len() < 2 {
        return;
    }
    let right = items.split_off(items.len() / 2);
    let mut left = std::mem::take(items);
    let mut right = right;
    stable_sort_by_less(&mut left, less);
    stable_sort_by_less(&mut right, less);
    let mut left = left.into_iter().peekable();
    let mut right = right.into_iter().peekable();
    while let (Some(a), Some(b)) = (left.peek(), right.peek()) {
        if less(b, a) {
            items.push(right.next().expect("peeked"));
        } else {
            items.push(left.next().expect("peeked"));
        }
    }
    items.extend(left);
    items.extend(right);
}

/// A `std::set` built from `items` in order: sorted, and an item equivalent to an earlier one is dropped.
pub fn ordered_set_by_less<T>(items: Vec<T>, less: impl Fn(&T, &T) -> bool) -> Vec<T> {
    let mut items = items;
    stable_sort_by_less(&mut items, &less);
    let mut out: Vec<T> = Vec::with_capacity(items.len());
    for item in items {
        if out.last().is_some_and(|last| !less(last, &item) && !less(&item, last)) {
            continue;
        }
        out.push(item);
    }
    out
}

pub fn str_num_cmp(a: &str, b: &str) -> i32 {
    let s1: Vec<char> = a.chars().collect();
    let s2: Vec<char> = b.chars().collect();
    let (mut i, mut j) = (0, 0);
    while i < s1.len() && j < s2.len() {
        let mut c1 = s1[i];
        let mut c2 = s2[j];
        if c1.is_ascii_digit() && c2.is_ascii_digit() {
            let mut nb1: i32 = 0;
            let mut nb2: i32 = 0;
            loop {
                nb1 = nb1.wrapping_mul(10).wrapping_add(s1[i] as i32 - '0' as i32);
                i += 1;
                if !(i < s1.len() && s1[i].is_ascii_digit()) {
                    break;
                }
            }
            loop {
                nb2 = nb2.wrapping_mul(10).wrapping_add(s2[j] as i32 - '0' as i32);
                j += 1;
                if !(j < s2.len() && s2[j].is_ascii_digit()) {
                    break;
                }
            }
            if nb1 < nb2 {
                return -1;
            }
            if nb1 > nb2 {
                return 1;
            }
            c1 = s1.get(i).copied().unwrap_or('\0');
            c2 = s2.get(j).copied().unwrap_or('\0');
        }
        if c1 < c2 {
            return -1;
        }
        if c1 > c2 {
            return 1;
        }
        if i < s1.len() {
            i += 1;
        }
        if j < s2.len() {
            j += 1;
        }
    }
    if i == s1.len() && j != s2.len() {
        -1
    } else if i != s1.len() && j == s2.len() {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn str_num_cmp_orders_numbers_by_value() {
        assert_eq!(str_num_cmp("2", "10"), -1);
        assert_eq!(str_num_cmp("A10", "A9"), 1);
        assert_eq!(str_num_cmp("1", "1"), 0);
        let mut v = vec![3, 1, 2, 1];
        stable_sort_by_less(&mut v, &|a: &i32, b: &i32| a < b);
        assert_eq!(v, vec![1, 1, 2, 3]);
        assert_eq!(ordered_set_by_less(vec![3, 1, 2, 1], |a, b| a < b), vec![1, 2, 3]);
    }
}
