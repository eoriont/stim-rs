use crate::StimError;

/// A dense 2D table of bits: row major, each row padded to whole bytes, little-endian bit order
/// within a byte. This is the layout of numpy arrays that Stim returns with `bit_packed=True`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitTable {
    rows: usize,
    cols: usize,
    data: Vec<u8>,
}

impl BitTable {
    /// Creates an all-zero table.
    ///
    /// # Panics
    /// Panics if `rows * ceil(cols / 8)` overflows `usize`.
    pub fn new(rows: usize, cols: usize) -> Self {
        // An unchecked product would wrap in release builds, leaving a tiny buffer behind a huge
        // shape that the bridge then trusts.
        let len = rows
            .checked_mul(cols.div_ceil(8))
            .unwrap_or_else(|| panic!("BitTable::new({rows}, {cols}) overflows usize"));
        Self {
            rows,
            cols,
            data: vec![0; len],
        }
    }

    /// Wraps already packed bytes. `data` must hold exactly `rows * ceil(cols / 8)` bytes.
    /// Unused high bits in the last byte of each row are cleared.
    pub fn from_packed(rows: usize, cols: usize, data: Vec<u8>) -> Result<Self, StimError> {
        if rows.checked_mul(cols.div_ceil(8)) != Some(data.len()) {
            return Err(StimError::InvalidArgument(format!(
                "a {rows}x{cols} bit table can't be backed by {} bytes",
                data.len()
            )));
        }
        let mut out = Self { rows, cols, data };
        out.clear_padding();
        Ok(out)
    }

    /// Zeroes the unused high bits in the last byte of each row, so that equal tables compare equal.
    fn clear_padding(&mut self) {
        let used = self.cols % 8;
        if used != 0 {
            let stride = self.row_stride();
            for byte in self.data.iter_mut().skip(stride - 1).step_by(stride) {
                *byte &= (1 << used) - 1;
            }
        }
    }

    /// Packs rows of bools. Every row must have length `cols`.
    pub fn from_rows<R: AsRef<[bool]>>(rows: &[R], cols: usize) -> Result<Self, StimError> {
        let mut out = Self::new(rows.len(), cols);
        for (r, row) in rows.iter().enumerate() {
            let row = row.as_ref();
            if row.len() != cols {
                return Err(StimError::InvalidArgument(format!(
                    "row {r} has {} bits but expected {cols}",
                    row.len()
                )));
            }
            for (c, &bit) in row.iter().enumerate() {
                out.set(r, c, bit);
            }
        }
        Ok(out)
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    /// The number of bytes backing each row.
    pub fn row_stride(&self) -> usize {
        self.cols.div_ceil(8)
    }

    /// Panics if out of range.
    pub fn get(&self, row: usize, col: usize) -> bool {
        assert!(
            row < self.rows && col < self.cols,
            "bit table index out of range"
        );
        self.data[row * self.row_stride() + col / 8] >> (col % 8) & 1 != 0
    }

    /// Panics if out of range.
    pub fn set(&mut self, row: usize, col: usize, value: bool) {
        assert!(
            row < self.rows && col < self.cols,
            "bit table index out of range"
        );
        let k = row * self.row_stride() + col / 8;
        let mask = 1 << (col % 8);
        if value {
            self.data[k] |= mask;
        } else {
            self.data[k] &= !mask;
        }
    }

    /// The packed bytes of one row. Panics if out of range.
    pub fn row(&self, row: usize) -> &[u8] {
        assert!(row < self.rows, "bit table row out of range");
        let n = self.row_stride();
        &self.data[row * n..(row + 1) * n]
    }

    pub fn row_bools(&self, row: usize) -> Vec<bool> {
        (0..self.cols).map(|c| self.get(row, c)).collect()
    }

    pub fn to_bools(&self) -> Vec<Vec<bool>> {
        (0..self.rows).map(|r| self.row_bools(r)).collect()
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.data
    }
}
