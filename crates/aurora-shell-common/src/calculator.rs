//! A bounded local launcher runner. No interpreter, subprocess, files or network.
struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl Parser<'_> {
    fn peek(&mut self) -> Option<u8> {
        while self.bytes.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
        self.bytes.get(self.at).copied()
    }
    fn atom(&mut self, depth: usize) -> Option<f64> {
        if depth > 16 {
            return None;
        }
        match self.peek()? {
            sign @ (b'-' | b'+') => {
                self.at += 1;
                let value = self.atom(depth + 1)?;
                Some(if sign == b'-' { -value } else { value })
            }
            b'(' => {
                self.at += 1;
                let value = self.expr(depth + 1)?;
                if self.peek() != Some(b')') {
                    return None;
                }
                self.at += 1;
                Some(value)
            }
            _ => {
                let start = self.at;
                while self
                    .bytes
                    .get(self.at)
                    .is_some_and(|c| c.is_ascii_digit() || *c == b'.')
                {
                    self.at += 1;
                }
                std::str::from_utf8(&self.bytes[start..self.at])
                    .ok()?
                    .parse()
                    .ok()
            }
        }
    }
    fn term(&mut self, depth: usize) -> Option<f64> {
        let mut v = self.atom(depth)?;
        while let Some(op @ (b'*' | b'/')) = self.peek() {
            self.at += 1;
            let rhs = self.atom(depth)?;
            v = if op == b'*' { v * rhs } else { v / rhs };
            if !v.is_finite() {
                return None;
            }
        }
        Some(v)
    }
    fn expr(&mut self, depth: usize) -> Option<f64> {
        let mut v = self.term(depth)?;
        while let Some(op @ (b'+' | b'-')) = self.peek() {
            self.at += 1;
            let rhs = self.term(depth)?;
            v = if op == b'+' { v + rhs } else { v - rhs };
        }
        Some(v)
    }
}
fn unit(name: &str) -> Option<(&'static str, f64)> {
    Some(match name {
        "mm" => ("length", 0.001),
        "cm" => ("length", 0.01),
        "m" => ("length", 1.),
        "km" => ("length", 1000.),
        "in" => ("length", 0.0254),
        "ft" => ("length", 0.3048),
        "mi" => ("length", 1609.344),
        "ms" => ("time", 0.001),
        "s" => ("time", 1.),
        "min" => ("time", 60.),
        "h" => ("time", 3600.),
        "d" => ("time", 86400.),
        "B" => ("bytes", 1.),
        "kB" => ("bytes", 1000.),
        "MB" => ("bytes", 1e6),
        "GB" => ("bytes", 1e9),
        "KiB" => ("bytes", 1024.),
        "MiB" => ("bytes", 1048576.),
        "GiB" => ("bytes", 1073741824.),
        _ => return None,
    })
}
pub fn answer(input: &str) -> Option<String> {
    if input.len() > 128 || !input.is_ascii() {
        return None;
    }
    let words: Vec<_> = input.split_whitespace().collect();
    if let [n, from, "to", to] = words.as_slice() {
        let (a, scale) = unit(from)?;
        let (b, div) = unit(to)?;
        let v = n.parse::<f64>().ok()? * scale / div;
        return (a == b && v.is_finite()).then(|| format!("{v} {to}"));
    }
    let mut p = Parser {
        bytes: input.as_bytes(),
        at: 0,
    };
    let v = p.expr(0)?;
    (p.peek().is_none() && v.is_finite()).then(|| v.to_string())
}
