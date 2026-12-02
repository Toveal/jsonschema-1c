use crate::formats::FORMATS;
use crate::retrieve_handler::RetrieveHandler;
use crate::variant_ext::VariantExt;
use addin1c::{
    addin_error, name, AddinResult, CStr1C, MethodInfo, Methods, PropInfo, ResultExt, SimpleAddin,
    Variant,
};
use jsonschema::Validator;
use serde_json::Value;
use std::collections::HashMap;
use std::error::Error;

pub struct JsonSchema1C {
    schema: Option<String>,
    compiled_schema: Option<Validator>,
    output_format: Option<String>,
    use_custom_formats: bool,
    last_error: Option<String>,
    schema_store: HashMap<jsonschema::Uri<String>, Value>,
    ignore_unknown_formats: bool,
    check_formats: bool,
    last_validation_errors: Option<String>,
    draft: Option<jsonschema::Draft>,
}

impl Default for JsonSchema1C {
    fn default() -> Self {
        Self {
            schema: None,
            compiled_schema: None,
            output_format: None,
            use_custom_formats: true,
            last_error: None,
            schema_store: HashMap::new(),
            ignore_unknown_formats: true,
            check_formats: true,
            last_validation_errors: None,
            draft: None,
        }
    }
}

impl SimpleAddin for JsonSchema1C {
    fn name() -> &'static CStr1C {
        name!("JsonSchema1C")
    }

    fn save_error(&mut self, err: Option<Box<dyn Error>>) {
        self.last_error = err.map(|e| e.to_string());
    }

    fn methods() -> &'static [MethodInfo<Self>] {
        &[
            MethodInfo {
                name: name!("GetLastError"),
                name_ru: Some(name!("ПолучитьОшибку")),
                keep_error: true,
                method: Methods::Method0(Self::get_last_error),
            },
            MethodInfo {
                name: name!("IsValid"),
                name_ru: Some(name!("Действителен")),
                keep_error: false,
                method: Methods::Method1(Self::check_valid),
            },
            MethodInfo {
                name: name!("Validate"),
                name_ru: Some(name!("Проверить")),
                keep_error: false,
                method: Methods::Method2(Self::validate),
            },
            MethodInfo {
                name: name!("AddScheme"),
                name_ru: Some(name!("ДобавитьСхему")),
                keep_error: false,
                method: Methods::Method1(Self::add_scheme),
            },
            MethodInfo {
                name: name!("DeleteScheme"),
                name_ru: Some(name!("УдалитьСхему")),
                keep_error: false,
                method: Methods::Method1(Self::delete_scheme),
            },
            MethodInfo {
                name: name!("DeleteAllSchemes"),
                name_ru: Some(name!("УдалитьВсеСхемы")),
                keep_error: false,
                method: Methods::Method0(Self::delete_all_schemes),
            },
            MethodInfo {
                name: name!("SetMainScheme"),
                name_ru: Some(name!("УстановитьОсновнуюСхему")),
                keep_error: false,
                method: Methods::Method1(Self::set_main_schema),
            },
            MethodInfo {
                name: name!("GetValidationError"),
                name_ru: Some(name!("ПолучитьОшибкиВалидации")),
                keep_error: false,
                method: Methods::Method0(Self::get_validation_errors),
            },
            MethodInfo {
                name: name!("ClearMainScheme"),
                name_ru: Some(name!("ОчиститьОсновнуюСхему")),
                keep_error: false,
                method: Methods::Method0(Self::clear_main_schema),
            },
            MethodInfo {
                name: name!("HasScheme"),
                name_ru: Some(name!("ЕстьСхема")),
                keep_error: false,
                method: Methods::Method1(Self::has_scheme),
            },
            MethodInfo {
                name: name!("GetSchemes"),
                name_ru: Some(name!("ПолучитьСхемы")),
                keep_error: false,
                method: Methods::Method0(Self::get_schemes),
            },
        ]
    }

    fn properties() -> &'static [PropInfo<Self>] {
        &[
            PropInfo {
                name: name!("Schema"),
                name_ru: Some(name!("Схема")),
                getter: Some(Self::get_schema),
                setter: None,
            },
            PropInfo {
                name: name!("Format"),
                name_ru: Some(name!("Формат")),
                getter: Some(Self::get_format),
                setter: Some(Self::set_format),
            },
            PropInfo {
                name: name!("UseCustomFormats"),
                name_ru: Some(name!("ИспользоватьДопФорматы")),
                getter: Some(Self::get_use_custom_formats),
                setter: Some(Self::set_use_custom_formats),
            },
            PropInfo {
                name: name!("Version"),
                name_ru: Some(name!("Версия")),
                getter: Some(Self::get_version),
                setter: None,
            },
            PropInfo {
                name: name!("IgnoreUnknownFormats"),
                name_ru: Some(name!("ИгнорироватьНеизвестныеФорматы")),
                getter: Some(Self::get_ignore_unknown_formats),
                setter: Some(Self::set_ignore_unknown_formats),
            },
            PropInfo {
                name: name!("CheckFormats"),
                name_ru: Some(name!("ПроверятьФорматы")),
                getter: Some(Self::get_check_formats),
                setter: Some(Self::set_check_formats),
            },
            PropInfo {
                name: name!("Draft"),
                name_ru: Some(name!("Стандарт")),
                getter: Some(Self::get_draft),
                setter: Some(Self::set_draft),
            },
        ]
    }
}

// PROPS: сигнатуры обработчиков задаёт SimpleAddin
#[allow(clippy::unnecessary_wraps, clippy::unused_self)]
impl JsonSchema1C {
    fn get_schema(&mut self, val: &mut Variant) -> AddinResult {
        val.set_str1c(self.schema.as_deref().unwrap_or_default())?;
        Ok(())
    }

    fn get_format(&mut self, val: &mut Variant) -> AddinResult {
        val.set_str1c(self.output_format.as_deref().unwrap_or_default())?;
        Ok(())
    }

    fn set_format(&mut self, val: &Variant) -> AddinResult {
        self.output_format = Some(val.get_string()?);
        Ok(())
    }

    fn get_use_custom_formats(&mut self, val: &mut Variant) -> AddinResult {
        val.set_bool(self.use_custom_formats);
        Ok(())
    }

    fn set_use_custom_formats(&mut self, val: &Variant) -> AddinResult {
        self.use_custom_formats = val.get_bool()?;
        Ok(())
    }

    fn get_version(&mut self, val: &mut Variant) -> AddinResult {
        val.set_str1c(env!("CARGO_PKG_VERSION"))?;
        Ok(())
    }

    fn get_ignore_unknown_formats(&mut self, val: &mut Variant) -> AddinResult {
        val.set_bool(self.ignore_unknown_formats);
        Ok(())
    }

    fn set_ignore_unknown_formats(&mut self, val: &Variant) -> AddinResult {
        self.ignore_unknown_formats = val.get_bool()?;
        Ok(())
    }

    fn get_check_formats(&mut self, val: &mut Variant) -> AddinResult {
        val.set_bool(self.check_formats);
        Ok(())
    }

    fn set_check_formats(&mut self, val: &Variant) -> AddinResult {
        self.check_formats = val.get_bool()?;
        Ok(())
    }

    fn get_draft(&mut self, val: &mut Variant) -> AddinResult {
        let draft = match self.draft {
            Some(jsonschema::Draft::Draft4) => "Draft4",
            Some(jsonschema::Draft::Draft6) => "Draft6",
            Some(jsonschema::Draft::Draft7) => "Draft7",
            Some(jsonschema::Draft::Draft201909) => "Draft201909",
            Some(jsonschema::Draft::Draft202012) => "Draft202012",
            Some(_) => "Unknown Draft",
            None => "",
        };
        val.set_str1c(draft)?;
        Ok(())
    }

    fn set_draft(&mut self, val: &Variant) -> AddinResult {
        let draft = match val.get_string()?.as_str() {
            "4" => jsonschema::Draft::Draft4,
            "6" => jsonschema::Draft::Draft6,
            "7" => jsonschema::Draft::Draft7,
            "2019-09" => jsonschema::Draft::Draft201909,
            "2020-12" => jsonschema::Draft::Draft202012,
            other => {
                return Err(addin_error!(
                    ru: "Неизвестный стандарт \"{other}\", допустимые значения: 4, 6, 7, 2019-09, 2020-12",
                    en: "Unknown draft \"{other}\", valid values: 4, 6, 7, 2019-09, 2020-12"
                ))
            }
        };
        self.draft = Some(draft);
        Ok(())
    }
}

// METHODS
#[allow(clippy::unnecessary_wraps)]
impl JsonSchema1C {
    fn get_last_error(&mut self, ret_val: &mut Variant) -> AddinResult {
        match self.last_error.as_deref() {
            Some(e) => ret_val.set_str1c(e)?,
            None => ret_val.set_empty(),
        }
        Ok(())
    }

    fn check_valid(&mut self, value: &mut Variant, ret_val: &mut Variant) -> AddinResult {
        let schema = self.get_schema_self()?;
        let check_value = value.get_json()?;
        ret_val.set_bool(schema.is_valid(&check_value));
        Ok(())
    }

    fn validate(
        &mut self,
        value: &mut Variant,
        result: &mut Variant,
        ret_val: &mut Variant,
    ) -> AddinResult {
        let schema = self.get_schema_self()?;
        let check_value = value.get_json()?;

        let errors: Vec<String> = schema
            .iter_errors(&check_value)
            .map(|e| self.format_validate_error(&e))
            .collect();

        let errors_json = serde_json::to_string(&errors)?;
        result.set_str1c(errors_json.as_str())?;
        self.last_validation_errors = Some(errors_json);

        ret_val.set_bool(errors.is_empty());
        Ok(())
    }

    fn add_scheme(&mut self, schema: &mut Variant, _ret_val: &mut Variant) -> AddinResult {
        let schema_value = schema.get_json()?;

        let schema_uri = schema_value
            .get("$id")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                addin_error!(
                    ru: "В схеме нет свойства '$id' (строка)",
                    en: "Schema has no '$id' property (string)"
                )
            })?;

        let uri = jsonschema::Uri::parse(schema_uri.to_string()).map_err(|_| {
            addin_error!(
                ru: "Некорректный URI в '$id': {schema_uri}",
                en: "Invalid URI in '$id': {schema_uri}"
            )
        })?;

        self.schema_store.insert(uri, schema_value);
        Ok(())
    }

    fn delete_scheme(&mut self, uri: &mut Variant, _ret_val: &mut Variant) -> AddinResult {
        let uri = uri.get_uri()?;
        self.schema_store.remove(&uri);
        Ok(())
    }

    fn delete_all_schemes(&mut self, _ret_val: &mut Variant) -> AddinResult {
        self.schema_store.clear();
        Ok(())
    }

    fn set_main_schema(&mut self, schema: &mut Variant, _ret_val: &mut Variant) -> AddinResult {
        let schema_value = schema.get_json()?;

        let mut options = jsonschema::options()
            .should_ignore_unknown_formats(self.ignore_unknown_formats)
            .should_validate_formats(self.check_formats);

        if self.use_custom_formats {
            for (name, func) in FORMATS {
                options = options.with_format(name, func);
            }
        }

        if let Some(d) = self.draft {
            options = options.with_draft(d);
        }

        self.compiled_schema = Some(
            options
                .with_retriever(RetrieveHandler::new(self.schema_store.clone()))
                .build(&schema_value)
                .map_err(|e| format!("{} {e}", e.instance_path()))
                .context("Ошибка компиляции схемы", "Schema compilation error")?,
        );
        self.schema = Some(schema_value.to_string());
        Ok(())
    }

    fn get_validation_errors(&mut self, ret_val: &mut Variant) -> AddinResult {
        match self.last_validation_errors.as_deref() {
            Some(e) => ret_val.set_str1c(e)?,
            None => ret_val.set_empty(),
        }
        Ok(())
    }

    fn clear_main_schema(&mut self, _ret_val: &mut Variant) -> AddinResult {
        self.schema = None;
        self.compiled_schema = None;
        Ok(())
    }

    fn has_scheme(&mut self, uri: &mut Variant, ret_val: &mut Variant) -> AddinResult {
        let uri = uri.get_uri()?;
        ret_val.set_bool(self.schema_store.contains_key(&uri));
        Ok(())
    }

    fn get_schemes(&mut self, ret_val: &mut Variant) -> AddinResult {
        let result = serde_json::to_string(&self.schema_store)?;
        ret_val.set_str1c(result)?;
        Ok(())
    }
}

impl JsonSchema1C {
    fn get_schema_self(&self) -> Result<&Validator, Box<dyn Error>> {
        self.compiled_schema.as_ref().ok_or_else(
            || addin_error!(ru: "Основная схема не установлена", en: "Main schema is not set"),
        )
    }

    fn format_validate_error(&self, error: &jsonschema::ValidationError) -> String {
        match &self.output_format {
            Some(fmt) => fmt
                .replace("{path}", &error.instance_path().to_string())
                .replace("{instance}", &error.instance().to_string())
                .replace("{schema_path}", &error.schema_path().to_string())
                .replace("{error}", &error.to_string()),
            None => error.to_string(),
        }
    }
}
