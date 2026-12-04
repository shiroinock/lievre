use std::ops::Range;

/// A block's range in the uniform list, and its index in the caller's blocks.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct BlockRows {
    pub rows: Range<usize>,
    pub block: usize,
}

/// Maps the rows of a diff view (pairs for split) to list rows. A tall block takes one
/// range in this map, regardless of how many uniform rows it occupies.
#[derive(Default)]
pub(crate) struct DisplayRows {
    lines: Vec<usize>,
    blocks: Vec<BlockRows>,
    count: usize,
}

impl DisplayRows {
    pub fn new(
        lines: usize,
        row_height: f32,
        blocks: impl IntoIterator<Item = (usize, usize, f32)>,
    ) -> Self {
        let mut blocks: Vec<_> = blocks
            .into_iter()
            .filter(|&(_, after, height)| after < lines && height.is_finite() && height > 0.0)
            .collect();
        // In split, a deletion and an addition may map to the same line.
        blocks.sort_by_key(|&(_, after, _)| after);
        let mut blocks = blocks.into_iter().peekable();
        let mut out = Self::default();
        for line in 0..lines {
            out.lines.push(out.count);
            out.count += 1;
            while blocks.peek().is_some_and(|&(_, after, _)| after == line) {
                let (block, _, height) = blocks.next().unwrap();
                let start = out.count;
                let slots = ((height / row_height) - 1e-3).ceil().max(1.0) as usize;
                let Some(end) = start
                    .checked_add(slots)
                    .filter(|&end| end <= usize::MAX - lines)
                else {
                    continue;
                };
                out.count = end;
                out.blocks.push(BlockRows {
                    rows: start..out.count,
                    block,
                });
            }
        }
        out
    }

    pub fn count(&self) -> usize {
        self.count
    }

    pub fn display(&self, line: usize) -> usize {
        self.lines.get(line).copied().unwrap_or(self.count)
    }

    pub fn line(&self, display: usize) -> Option<usize> {
        self.lines.binary_search(&display).ok()
    }

    pub fn block(&self, display: usize) -> Option<usize> {
        let at = self
            .blocks
            .partition_point(|block| block.rows.end <= display);
        self.blocks
            .get(at)
            .filter(|block| block.rows.start <= display)
            .map(|block| block.block)
    }

    pub fn band(&self, lines: Range<usize>) -> Range<usize> {
        self.display(lines.start)..self.display(lines.end)
    }

    pub fn visible_blocks(&self, visible: Range<usize>) -> &[BlockRows] {
        if visible.is_empty() {
            return &[];
        }
        let start = self
            .blocks
            .partition_point(|block| block.rows.end <= visible.start);
        let end = self
            .blocks
            .partition_point(|block| block.rows.start < visible.end);
        &self.blocks[start..end]
    }

    pub fn block_rows(&self) -> &[BlockRows] {
        &self.blocks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tolerates_rounding_near_whole_rows() {
        let rows = DisplayRows::new(1, 24.0, [(0, 0, 72.00001), (1, 0, 72.1), (2, 0, 0.01)]);
        assert_eq!(rows.block_rows()[0].rows, 1..4);
        assert_eq!(rows.block_rows()[1].rows, 4..8);
        assert_eq!(rows.block_rows()[2].rows, 8..9);
    }

    #[test]
    fn rounds_up_and_preserves_order_at_the_same_line() {
        let rows = DisplayRows::new(
            3,
            24.0,
            [(0, 2, 1.0), (1, 0, 24.0), (2, 0, 24.5), (3, 1, 48.0)],
        );
        assert_eq!(rows.count(), 9);
        assert_eq!(
            (0..3).map(|i| rows.display(i)).collect::<Vec<_>>(),
            [0, 4, 7]
        );
        assert_eq!(
            (0..9).map(|i| rows.line(i)).collect::<Vec<_>>(),
            [
                Some(0),
                None,
                None,
                None,
                Some(1),
                None,
                None,
                Some(2),
                None
            ]
        );
        assert_eq!(
            (0..9).map(|i| rows.block(i)).collect::<Vec<_>>(),
            [
                None,
                Some(1),
                Some(2),
                Some(2),
                None,
                Some(3),
                Some(3),
                None,
                Some(0)
            ]
        );
        assert_eq!(rows.band(0..1), 0..4);
        assert_eq!(rows.band(1..3), 4..9);
        assert_eq!(rows.band(2..2), 7..7);
        assert_eq!(
            rows.visible_blocks(3..5),
            &[BlockRows {
                rows: 2..4,
                block: 2
            }]
        );
        assert!(rows.visible_blocks(4..5).is_empty());
    }

    #[test]
    fn invalid_anchors_and_heights_take_no_rows() {
        let rows = DisplayRows::new(
            1,
            24.0,
            [
                (0, 1, 24.0),
                (1, 0, 0.0),
                (2, 0, -1.0),
                (3, 0, f32::NAN),
                (4, 0, f32::INFINITY),
            ],
        );
        assert_eq!(rows.count(), 1);
        assert_eq!(rows.line(0), Some(0));
        assert_eq!(rows.block(0), None);
        let empty = DisplayRows::new(0, 24.0, [(0, 0, 24.0)]);
        assert_eq!(empty.count(), 0);
        assert_eq!(empty.line(0), None);
    }
}
