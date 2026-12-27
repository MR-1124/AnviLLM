//! From the model's indentation to that of the file, learned from the lines that both have.

pub struct Indent {
    /// The model's, and the file's.
    pairs: Vec<(String, String)>,
}

fn of(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

impl Indent {
    pub fn learn<'t>(lines: impl Iterator<Item = (&'t str, &'t str)>) -> Self {
        let written = lines.filter(|(model, _)| !model.trim().is_empty());
        Self { pairs: written.map(|(model, file)| (of(model).to_owned(), of(file).to_owned())).collect() }
    }

    /// A new line of the model the way the file would have it. `None` if that is not clear.
    pub fn fit(&self, line: &str) -> Option<String> {
        if line.trim().is_empty() {
            return Some(line.to_owned());
        }
        let model = of(line);
        let indent = self.moved(model).or_else(|| self.like_another(model))?;
        Some(indent + line.trim_start())
    }

    /// All lines are too far in or out by the same.
    fn moved(&self, model: &str) -> Option<String> {
        let (first, file) = self.pairs.first()?;
        if let Some(more) = file.strip_suffix(first.as_str()) {
            let all = self.pairs.iter().all(|(model, file)| file.strip_suffix(model.as_str()) == Some(more));
            return all.then(|| format!("{more}{model}"));
        }
        let less = first.strip_suffix(file.as_str())?;
        let all = self.pairs.iter().all(|(model, file)| model.strip_suffix(file.as_str()) == Some(less));
        all.then(|| model.strip_prefix(less).map(str::to_owned)).flatten()
    }

    /// The one of a line with the same indentation, or of the deepest one above it.
    fn like_another(&self, model: &str) -> Option<String> {
        let above = self.pairs.iter().filter(|(other, _)| model.starts_with(other.as_str()));
        let (nearest, file) = above.max_by_key(|(other, _)| other.len())?;
        // The same indentation stands for two in the file.
        if self.pairs.iter().any(|(other, another)| other == nearest && another != file) {
            return None;
        }
        let indent = format!("{file}{}", &model[nearest.len()..]);
        let mixed = indent.contains('\t') && indent.contains(' ') && nearest != model;
        (!mixed).then_some(indent)
    }
}
