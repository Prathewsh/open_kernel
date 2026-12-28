const USAGE: &str = "usage: calc <num1> <+|-|*|/|%> <num2>";

pub(crate) fn evaluate(args: &str) -> Result<(i64, &str, i64, i64), &'static str> {
    let mut parts = args.split_whitespace();
    let left: i64 = parts.next().ok_or(USAGE)?.parse().map_err(|_| USAGE)?;
    let op = parts.next().ok_or(USAGE)?;
    let right: i64 = parts.next().ok_or(USAGE)?.parse().map_err(|_| USAGE)?;
    if parts.next().is_some() {
        return Err(USAGE);
    }

    let result = match op {
        "+" => left.checked_add(right),
        "-" => left.checked_sub(right),
        "*" => left.checked_mul(right),
        "/" | "%" if right == 0 => return Err("calc error: division by zero"),
        "/" => left.checked_div(right),
        "%" => left.checked_rem(right),
        _ => return Err("calc error: invalid operator"),
    }
    .ok_or("calc error: integer overflow")?;
    Ok((left, op, right, result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_arithmetic() {
        for (op, expected) in [("+", -5), ("-", -9), ("*", -14), ("/", -3), ("%", -1)] {
            let input = format!(" -7  {op} 2 ");
            assert_eq!(evaluate(&input), Ok((-7, op, 2, expected)));
        }
    }

    #[test]
    fn overflow() {
        for input in [
            "9223372036854775807 + 1",
            "-9223372036854775808 - 1",
            "9223372036854775807 * 2",
            "-9223372036854775808 / -1",
            "-9223372036854775808 % -1",
        ] {
            assert_eq!(evaluate(input), Err("calc error: integer overflow"));
        }
    }

    #[test]
    fn invalid_input() {
        for input in ["", "1 +", "1 + two", "1 + 2 3", "9223372036854775808 + 1"] {
            assert_eq!(evaluate(input), Err(USAGE));
        }
        for input in ["1 / 0", "1 % 0"] {
            assert_eq!(evaluate(input), Err("calc error: division by zero"));
        }
        assert_eq!(evaluate("1 ^ 2"), Err("calc error: invalid operator"));
    }
}
