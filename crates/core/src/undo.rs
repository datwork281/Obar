//! What was just taken off a list, to be put back where it was.

/// Remembers places, so one after the other can be taken away and all of it brought back.
#[derive(Clone, Debug)]
pub struct Bin<T>(Vec<(usize, T)>);

impl<T> Default for Bin<T> {
    fn default() -> Self {
        Bin(vec![])
    }
}
impl<T> Bin<T> {
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Take one thing off the list. Whether there was one.
    pub fn take(&mut self, list: &mut Vec<T>, at: usize) -> bool {
        let there = at < list.len();
        if there {
            self.0.push((at, list.remove(at)));
        }
        there
    }
    /// The last one taken goes back first, so every place is right again.
    pub fn put_back(&mut self, list: &mut Vec<T>) {
        while let Some((at, x)) = self.0.pop() {
            list.insert(at.min(list.len()), x);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn everything_is_back_in_its_place() {
        let all = vec!['a', 'b', 'c', 'd'];
        for order in [[0, 0, 0], [2, 1, 0], [1, 2, 0], [3, 0, 1]] {
            let (mut list, mut bin) = (all.clone(), Bin::default());
            for at in order {
                assert!(bin.take(&mut list, at));
            }
            assert_eq!((list.len(), bin.len()), (1, 3));
            bin.put_back(&mut list);
            assert_eq!(list, all, "{order:?}");
            assert!(bin.is_empty());
        }
    }
    #[test]
    fn a_list_that_changed_meanwhile() {
        let (mut list, mut bin) = (vec![1, 2, 3], Bin::default());
        assert!(!bin.take(&mut list, 3));
        assert!(bin.take(&mut list, 2));
        list.clear();
        bin.put_back(&mut list);
        assert_eq!(list, [3]);
    }
}
