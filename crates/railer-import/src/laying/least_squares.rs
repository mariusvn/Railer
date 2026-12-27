//! Small dense systems.

/// Cholesky factorisation of a symmetric matrix stored in full. `None` when it is not positive
/// definite.
pub(super) fn solve_symmetric(mut matrix: Vec<f64>, mut values: Vec<f64>) -> Option<Vec<f64>> {
    let size = values.len();
    for row in 0..size {
        for column in 0..=row {
            let known: f64 = (0..column)
                .map(|index| matrix[row * size + index] * matrix[column * size + index])
                .sum();
            let remainder = matrix[row * size + column] - known;
            matrix[row * size + column] = if row == column {
                if remainder.is_nan() || remainder <= 0.0 {
                    return None;
                }
                remainder.sqrt()
            } else {
                remainder / matrix[column * size + column]
            };
        }
    }
    for row in 0..size {
        let known: f64 = (0..row)
            .map(|index| matrix[row * size + index] * values[index])
            .sum();
        values[row] = (values[row] - known) / matrix[row * size + row];
    }
    for row in (0..size).rev() {
        let known: f64 = (row + 1..size)
            .map(|index| matrix[index * size + row] * values[index])
            .sum();
        values[row] = (values[row] - known) / matrix[row * size + row];
    }
    Some(values)
}

/// Weighted least squares. `rows` are coefficients, then the expected value, then the weight.
pub(super) fn solve_rows(size: usize, rows: &[(Vec<f64>, f64, f64)]) -> Option<Vec<f64>> {
    let mut matrix = vec![0.0; size * size];
    let mut values = vec![0.0; size];
    for (coefficients, expected, weight) in rows {
        for (row, coefficient) in coefficients.iter().enumerate() {
            if *coefficient == 0.0 {
                continue;
            }
            values[row] += weight * coefficient * expected;
            for (column, other) in coefficients.iter().enumerate() {
                matrix[row * size + column] += weight * coefficient * other;
            }
        }
    }
    solve_symmetric(matrix, values)
}
