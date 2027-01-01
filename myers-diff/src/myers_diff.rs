#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn insert_one() {
        let from = vec![0, 1, 2];
        let to = vec![0, 1, 2, 3];
        assert_eq!(myers_diff(from, to), 1)
    }
    #[test]
    fn delete_one() {
        let from = vec![0, 1, 2];
        let to = vec![0, 2];
        assert_eq!(myers_diff(from, to), 1);
    }
}
