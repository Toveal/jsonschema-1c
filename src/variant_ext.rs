use std::error::Error;

use addin1c::{Localized, ParamValue, ResultExt, ValueKind, Variant};
use jsonschema::Uri;
use serde_json::Value;

/// Получение из [`Variant`] значений, специфичных для компоненты
pub trait VariantExt {
    /// JSON из строки или двоичных данных
    fn get_json(&self) -> Result<Value, Box<dyn Error>>;

    /// URI из строки
    fn get_uri(&self) -> Result<Uri<String>, Box<dyn Error>>;
}

impl VariantExt for Variant<'_> {
    fn get_json(&self) -> Result<Value, Box<dyn Error>> {
        let value = match self.get() {
            ParamValue::Str(_) => serde_json::from_str(&self.get_string()?),
            ParamValue::Blob(b) => serde_json::from_slice(b),
            _ => return Err(self.type_error(ValueKind::String).into()),
        };
        value.with_context(|| {
            let (ru, en) = place(self);
            (
                format!("{ru}некорректный JSON"),
                format!("{en}invalid JSON"),
            )
        })
    }

    fn get_uri(&self) -> Result<Uri<String>, Box<dyn Error>> {
        let s = self.get_string()?;
        Uri::parse(s.clone()).map_err(|_| {
            let (ru, en) = place(self);
            Localized::new(
                format!("{ru}некорректный URI: {s}"),
                format!("{en}invalid URI: {s}"),
            )
            .into()
        })
    }
}

/// Описание места ошибки: "параметр N" для метода, пусто для свойства
fn place(variant: &Variant) -> (String, String) {
    match variant.param_index() {
        Some(i) => (
            format!("параметр {}: ", i + 1),
            format!("parameter {}: ", i + 1),
        ),
        None => (String::new(), String::new()),
    }
}
