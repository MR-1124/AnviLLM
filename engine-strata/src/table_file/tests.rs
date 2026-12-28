//! With tiny made-up files: a model without its table, in one file or in two, and tables of all kinds.

use super::*;

const NORM: &str = "blk.0.attn_norm.weight";
const F32: u32 = 0;
const Q8_0: u32 = 8;
const I8: u32 = 24;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("anvillm-table-file-{name}-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("elsewhere")).unwrap();
        Self(folder)
    }

    fn write(&self, name: &str, file: &File) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, file.bytes()).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn text(out: &mut Vec<u8>, text: &str) {
    out.extend((text.len() as u64).to_le_bytes());
    out.extend(text.as_bytes());
}

/// A GGUF file with values and at most one tensor.
#[derive(Default)]
struct File {
    values: Vec<u8>,
    count: u64,
    tensor: Option<(&'static str, u32, [u64; 2])>,
}

impl File {
    fn text(mut self, name: &str, value: &str) -> Self {
        text(&mut self.values, name);
        self.values.extend(8_u32.to_le_bytes());
        text(&mut self.values, value);
        self.count += 1;
        self
    }

    fn number(mut self, name: &str, value: u32) -> Self {
        text(&mut self.values, name);
        self.values.extend(4_u32.to_le_bytes());
        self.values.extend(value.to_le_bytes());
        self.count += 1;
        self
    }

    fn list(mut self, name: &str, all: &[u32]) -> Self {
        text(&mut self.values, name);
        self.values.extend(9_u32.to_le_bytes());
        self.values.extend(4_u32.to_le_bytes());
        self.values.extend((all.len() as u64).to_le_bytes());
        self.values.extend(all.iter().flat_map(|one| one.to_le_bytes()));
        self.count += 1;
        self
    }

    fn tensor(mut self, name: &'static str, kind: u32, size: [u64; 2]) -> Self {
        self.tensor = Some((name, kind, size));
        self
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = b"GGUF".to_vec();
        out.extend(3_u32.to_le_bytes());
        out.extend(u64::from(self.tensor.is_some()).to_le_bytes());
        out.extend(self.count.to_le_bytes());
        out.extend(&self.values);
        let mut data = 0;
        if let Some((name, kind, size)) = self.tensor {
            text(&mut out, name);
            out.extend(2_u32.to_le_bytes());
            out.extend(size.iter().flat_map(|one| one.to_le_bytes()));
            out.extend(kind.to_le_bytes());
            out.extend(0_u64.to_le_bytes());
            data = GgmlType::from_u32(kind).map_or(size[0] as usize, |kind| kind.row_bytes(size[0])) * size[1] as usize;
        }
        out.resize(out.len().next_multiple_of(32) + data, 7);
        out
    }
}

/// Two heads of 10 rows, 32 numbers wide.
fn model() -> File {
    File::default()
        .text("general.architecture", "qwen4exp")
        .number("qwen4exp.embedding_length_per_layer_input", 32)
        .number("qwen4exp.ple.heads_per_ngram", 1)
        .list("qwen4exp.ple.head_offsets", &[0, 10])
        .list("qwen4exp.ple.head_vocab_sizes", &[10, 10])
        .tensor(NORM, F32, [32, 1])
}

fn table() -> File {
    File::default().tensor(TABLE, Q8_0, [32, 20])
}

fn config(model: &Path, ple: Option<&Path>) -> Config {
    Config { model: model.to_owned(), ple: ple.map(Path::to_owned), ..Config::default() }
}

fn opened(config: &Config) -> Result<PathBuf> {
    let file = open(config, MoeOptions::default())?;
    assert!(file.tensors.contains_key(NORM));
    Ok(file.file_of(&file.tensors[TABLE]).0.to_owned())
}

#[test]
fn any_name_and_any_folder_will_do() {
    let folder = Folder::new("any");
    let model = folder.write("trunk.gguf", &model());
    let table = folder.write("elsewhere/lookup.gguf", &table());
    let before = std::fs::read(&table).unwrap();
    let with = config(&model, Some(&table));
    assert_eq!(opened(&with).unwrap(), table);
    assert_eq!(files(&with), [model.clone(), table.clone()]);
    let bytes = |file: &Path| std::fs::metadata(file).unwrap().len();
    assert_eq!(sizes(&with), Some((bytes(&model) + bytes(&table), Some(bytes(&table)))));
    assert_eq!(std::fs::read(&table).unwrap(), before);

    let without = format!("{:#}", opened(&config(&model, None)).unwrap_err());
    assert!(without.contains("\"PLE file\" in Settings"), "{without}");
}

#[test]
fn it_stands_in_for_the_second_part() {
    let folder = Folder::new("parts");
    let part = |file: File, number| file.number("split.count", 2).number("split.no", number);
    let first = folder.write("m-00001-of-00002.gguf", &part(model(), 0));
    // The second part itself, moved and renamed, and a table that was never a part.
    let moved = folder.write("elsewhere/ple.gguf", &part(table(), 1));
    let other = folder.write("elsewhere/other.gguf", &table());
    for file in [&moved, &other] {
        let with = config(&first, Some(file));
        assert_eq!(&opened(&with).unwrap(), file, "the second part is missing");
        assert_eq!(files(&with), [first.clone(), file.clone()]);
    }
    assert!(format!("{:#}", opened(&config(&first, None)).unwrap_err()).contains("\"PLE file\""));

    let second = folder.write("m-00002-of-00002.gguf", &part(table(), 1));
    let with = config(&first, Some(&other));
    assert_eq!(opened(&with).unwrap(), other, "the chosen one wins");
    assert_eq!(files(&with), [first.clone(), other]);
    let empty = config(&first, None);
    assert_eq!(opened(&empty).unwrap(), second, "without a choice everything is as it was");
    assert_eq!(files(&empty), [first.clone(), second.clone()]);
    let same = config(&first, Some(&second));
    assert_eq!(opened(&same).unwrap(), second);
    assert_eq!(files(&same), [first, second]);
}

#[test]
fn a_file_that_does_not_fit_is_refused_with_the_reason() {
    let folder = Folder::new("wrong");
    let model = folder.write("trunk.gguf", &model());
    let multipliers = |last| File::default().text("general.architecture", "x").list("x.ple.head_offsets", &[0, last]);
    let cases = [
        ("whole.gguf", File::default().tensor(NORM, F32, [32, 1]), "no PLE table in whole.gguf"),
        ("wide.gguf", File::default().tensor(TABLE, Q8_0, [64, 20]), "its rows have 64 numbers, this model needs 32"),
        ("short.gguf", File::default().tensor(TABLE, Q8_0, [32, 19]), "it has 19 rows, this model needs 20"),
        ("own-kind.gguf", File::default().tensor(TABLE, I8, [32, 20]), "can't read"),
        ("other.gguf", multipliers(11).tensor(TABLE, Q8_0, [32, 21]), "made for another model"),
    ];
    for (name, file, why) in cases {
        let file = folder.write(name, &file);
        let said = format!("{:#}", opened(&config(&model, Some(&file))).unwrap_err());
        assert!(said.contains(why), "{name}: {said}");
    }
    let same = folder.write("same.gguf", &multipliers(10).tensor(TABLE, Q8_0, [32, 20]));
    check(&model, &same).unwrap();

    let not_gguf = folder.0.join("Compact.strata");
    std::fs::write(&not_gguf, b"STRATA of another form").unwrap();
    assert!(format!("{:#}", check(&model, &not_gguf).unwrap_err()).contains("not a GGUF file"));
    let cut = folder.0.join("cut.gguf");
    let whole = table().bytes();
    std::fs::write(&cut, &whole[..whole.len() - 40]).unwrap();
    assert!(format!("{:#}", check(&model, &cut).unwrap_err()).contains("truncated"));
    assert!(format!("{:#}", check(&model, &folder.0.join("gone.gguf")).unwrap_err()).contains("not found"));
}

#[test]
fn a_model_without_a_table_has_no_use_for_the_file() {
    let folder = Folder::new("none");
    let small = folder.write("small.gguf", &File::default().text("general.architecture", "qwen35").tensor(NORM, F32, [32, 1]));
    let table = folder.write("ple.gguf", &table());
    assert_eq!(uses_table(&small), Some(false));
    assert_eq!(uses_table(&folder.write("trunk.gguf", &model())), Some(true));
    assert_eq!(uses_table(&folder.0.join("gone.gguf")), None);
    let with = config(&small, Some(&table));
    assert!(!open(&with, MoeOptions::default()).unwrap().tensors.contains_key(TABLE));
    assert_eq!(files(&with), [small]);
}
