mod myers_diff;

use std::collections::HashMap;

pub enum EditAction<S> {
    Insert(usize /*x*/, Vec<S>),
    Delete(usize /*x*/),
}

/// Returns length of longest common subsequence
pub fn myers_diff<S: Eq + PartialEq>(from: Vec<S>, to: Vec<S>) -> usize {
    let m = from.len();
    let n = to.len();
    let max: isize = m as isize + n as isize;
    // let mut edit_actions = vec![];
    let mut v: Vec<HashMap<isize, isize>> = Vec::with_capacity(max as usize + 1);
    let mut v_0: HashMap<isize, isize> = HashMap::new();
    v_0.insert(0, 0);
    v.push(v_0);

    let mut result = 0;

    for d in 0..max {
        let mut v_d = HashMap::new();

        for k in (-d..=d).step_by(2) {
            let mut x = if k == -d
                || (k != d
                    && v[d as usize].get(&(k + 1)).unwrap() > v[d as usize].get(&(k + 1)).unwrap())
            {
                // vertical move
                *v[d as usize].get(&(k + 1)).unwrap()
            } else {
                *v[d as usize].get(&(k - 1)).unwrap()
            };
            let mut y = k - x;
            while x < to.len() as isize
                && y < from.len() as isize
                && from[y as usize] == to[x as usize]
            {
                x += 1;
                y += 1;
            }

            // *v[d as usize + 1].get_mut(&k).unwrap() = x;
            v_d.insert(k, x);
            if x == n as isize && y == m as isize {
                result = d;
            }
        }
        v.push(v_d);
    }

    result as usize
}
