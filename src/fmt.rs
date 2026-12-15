//! Lengths as a shop writes them: 23-5/8 (inches, to a sixteenth) or 600 (mm).

/// `inches` rounded to 1/`den` and written as whole-fraction: 34-1/2, 24, 3/16.
pub fn inches(inches: f64, den: u32) -> String {
    let den = den.max(1) as i64;
    let total = (inches * den as f64).round() as i64;
    let sign = if total < 0 { "-" } else { "" };
    let total = total.abs();
    let (whole, mut num, mut d) = (total / den, total % den, den);
    while num > 0 && num % 2 == 0 && d % 2 == 0 {
        num /= 2;
        d /= 2;
    }
    match (whole, num) {
        (w, 0) => format!("{sign}{w}"),
        (0, n) => format!("{sign}{n}/{d}"),
        (w, n) => format!("{sign}{w}-{n}/{d}"),
    }
}

/// A length given in `from` ("in" or "mm") written in `to`.
pub fn length(value: f64, from: &str, to: &str, den: u32) -> String {
    let mm = if from == "in" { value * 25.4 } else { value };
    match to {
        "mm" => format!("{}", mm.round() as i64),
        _ => inches(mm / 25.4, den),
    }
}

/// The scale a drawing at 1:`n` is, as an architect writes it: 1:12 is 1" = 1'-0".
pub fn arch_scale(n: f64, units: &str) -> String {
    match units {
        "mm" => format!("1:{}", n.round() as i64),
        _ => format!("{}\" = 1'-0\"", inches(12.0 / n, 64)),
    }
}

/// `n` of "1:n".
pub fn scale_n(scale: &str) -> Result<f64, String> {
    let (a, b) = scale.split_once(':').ok_or(format!("scale `{scale}`: write it as 1:12"))?;
    let (a, b) = (a.trim().parse::<f64>(), b.trim().parse::<f64>());
    match (a, b) {
        (Ok(a), Ok(b)) if a > 0.0 && b > 0.0 => Ok(b / a),
        _ => Err(format!("scale `{scale}`: write it as 1:12")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractions() {
        assert_eq!(inches(23.625, 16), "23-5/8");
        assert_eq!(inches(34.5, 16), "34-1/2");
        assert_eq!(inches(24.0, 16), "24");
        assert_eq!(inches(0.1875, 16), "3/16");
        assert_eq!(inches(3.937008, 16), "3-15/16");
        assert_eq!(length(600.0, "mm", "in", 16), "23-5/8");
        assert_eq!(length(24.0, "in", "mm", 16), "610");
    }

    #[test]
    fn scales() {
        assert_eq!(scale_n("1:12").unwrap(), 12.0);
        assert_eq!(arch_scale(12.0, "in"), "1\" = 1'-0\"");
        assert_eq!(arch_scale(24.0, "in"), "1/2\" = 1'-0\"");
        assert_eq!(arch_scale(48.0, "in"), "1/4\" = 1'-0\"");
        assert_eq!(arch_scale(8.0, "in"), "1-1/2\" = 1'-0\"");
        assert_eq!(arch_scale(20.0, "mm"), "1:20");
        assert!(scale_n("12").is_err());
    }
}
