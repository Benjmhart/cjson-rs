use std::fmt;

/// An owned cJSON value. Object members are ordered and duplicate keys are kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Json {
    #[default]
    Invalid,
    False,
    True,
    Null,
    Number(f64),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
    /// Unvalidated JSON text, printed verbatim just like `cJSON_Raw`.
    Raw(String),
}

/// The public cJSON type tags represented by [`Json`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JsonType {
    Invalid,
    False,
    True,
    Null,
    Number,
    String,
    Array,
    Object,
    Raw,
}

impl Json {
    pub const fn null() -> Self {
        Self::Null
    }
    pub const fn array() -> Self {
        Self::Array(Vec::new())
    }
    pub const fn object() -> Self {
        Self::Object(Vec::new())
    }
    pub fn bool(value: bool) -> Self {
        if value { Self::True } else { Self::False }
    }
    pub fn string(value: impl Into<String>) -> Self {
        Self::String(value.into())
    }
    pub fn raw(value: impl Into<String>) -> Self {
        Self::Raw(value.into())
    }

    pub const fn json_type(&self) -> JsonType {
        match self {
            Self::Invalid => JsonType::Invalid,
            Self::False => JsonType::False,
            Self::True => JsonType::True,
            Self::Null => JsonType::Null,
            Self::Number(_) => JsonType::Number,
            Self::String(_) => JsonType::String,
            Self::Array(_) => JsonType::Array,
            Self::Object(_) => JsonType::Object,
            Self::Raw(_) => JsonType::Raw,
        }
    }

    pub const fn is_invalid(&self) -> bool {
        matches!(self, Self::Invalid)
    }
    pub const fn is_false(&self) -> bool {
        matches!(self, Self::False)
    }
    pub const fn is_true(&self) -> bool {
        matches!(self, Self::True)
    }
    pub const fn is_bool(&self) -> bool {
        matches!(self, Self::False | Self::True)
    }
    pub const fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }
    pub const fn is_number(&self) -> bool {
        matches!(self, Self::Number(_))
    }
    pub const fn is_string(&self) -> bool {
        matches!(self, Self::String(_))
    }
    pub const fn is_array(&self) -> bool {
        matches!(self, Self::Array(_))
    }
    pub const fn is_object(&self) -> bool {
        matches!(self, Self::Object(_))
    }
    pub const fn is_raw(&self) -> bool {
        matches!(self, Self::Raw(_))
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }

    /// The deprecated cJSON `valueint` projection, including saturation.
    pub fn value_int(&self) -> Option<i32> {
        self.as_number().map(|number| {
            if number.is_nan() {
                // Rust defines a NaN float-to-int cast as zero. This also avoids
                // reproducing C's undefined behavior for a manually-created NaN.
                0
            } else if number >= i32::MAX as f64 {
                i32::MAX
            } else if number <= i32::MIN as f64 {
                i32::MIN
            } else {
                number as i32
            }
        })
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_array_mut(&mut self) -> Option<&mut Vec<Json>> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&[(String, Json)]> {
        match self {
            Self::Object(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_object_mut(&mut self) -> Option<&mut Vec<(String, Json)>> {
        match self {
            Self::Object(items) => Some(items),
            _ => None,
        }
    }

    /// Number of children, or zero for non-container values.
    pub fn len(&self) -> usize {
        match self {
            Self::Array(items) => items.len(),
            Self::Object(items) => items.len(),
            _ => 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get_index(&self, index: usize) -> Option<&Json> {
        match self {
            Self::Array(items) => items.get(index),
            _ => None,
        }
    }

    pub fn get_index_mut(&mut self, index: usize) -> Option<&mut Json> {
        match self {
            Self::Array(items) => items.get_mut(index),
            _ => None,
        }
    }

    /// Get the first matching object member using cJSON's ASCII-case-insensitive lookup.
    pub fn get(&self, key: &str) -> Option<&Json> {
        self.get_impl(key, false)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Json> {
        let index = self.member_position(key, false)?;
        match self {
            Self::Object(items) => Some(&mut items[index].1),
            _ => None,
        }
    }

    /// Get the first exactly matching object member.
    pub fn get_case_sensitive(&self, key: &str) -> Option<&Json> {
        self.get_impl(key, true)
    }

    pub fn get_case_sensitive_mut(&mut self, key: &str) -> Option<&mut Json> {
        let index = self.member_position(key, true)?;
        match self {
            Self::Object(items) => Some(&mut items[index].1),
            _ => None,
        }
    }

    fn get_impl(&self, key: &str, case_sensitive: bool) -> Option<&Json> {
        let index = self.member_position(key, case_sensitive)?;
        match self {
            Self::Object(items) => Some(&items[index].1),
            _ => None,
        }
    }

    fn member_position(&self, key: &str, case_sensitive: bool) -> Option<usize> {
        let Self::Object(items) = self else {
            return None;
        };
        items
            .iter()
            .position(|(candidate, _)| key_eq(candidate, key, case_sensitive))
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// Append to an array. Returns false when called on another type.
    pub fn push(&mut self, item: Json) -> bool {
        match self {
            Self::Array(items) => {
                items.push(item);
                true
            }
            _ => false,
        }
    }

    /// Append an object member. Duplicate keys are intentionally allowed.
    pub fn add(&mut self, key: impl Into<String>, item: Json) -> bool {
        match self {
            Self::Object(items) => {
                items.push((key.into(), item));
                true
            }
            _ => false,
        }
    }

    /// Insert before `index`, or append when `index` is past the end.
    pub fn insert(&mut self, index: usize, item: Json) -> bool {
        match self {
            Self::Array(items) => {
                items.insert(index.min(items.len()), item);
                true
            }
            _ => false,
        }
    }

    pub fn detach(&mut self, index: usize) -> Option<Json> {
        match self {
            Self::Array(items) if index < items.len() => Some(items.remove(index)),
            _ => None,
        }
    }

    pub fn detach_key(&mut self, key: &str) -> Option<Json> {
        self.detach_key_impl(key, false)
    }
    pub fn detach_key_case_sensitive(&mut self, key: &str) -> Option<Json> {
        self.detach_key_impl(key, true)
    }

    fn detach_key_impl(&mut self, key: &str, case_sensitive: bool) -> Option<Json> {
        let index = self.member_position(key, case_sensitive)?;
        match self {
            Self::Object(items) => Some(items.remove(index).1),
            _ => None,
        }
    }

    pub fn delete(&mut self, index: usize) -> bool {
        self.detach(index).is_some()
    }
    pub fn delete_key(&mut self, key: &str) -> bool {
        self.detach_key(key).is_some()
    }
    pub fn delete_key_case_sensitive(&mut self, key: &str) -> bool {
        self.detach_key_case_sensitive(key).is_some()
    }

    /// Replace an array element, returning its old value.
    pub fn replace(&mut self, index: usize, replacement: Json) -> Option<Json> {
        let slot = self.get_index_mut(index)?;
        Some(std::mem::replace(slot, replacement))
    }

    /// Replace the first matching member. As in cJSON, the supplied spelling
    /// becomes the new key even when lookup was case-insensitive.
    pub fn replace_key(&mut self, key: &str, replacement: Json) -> Option<Json> {
        self.replace_key_impl(key, replacement, false)
    }

    pub fn replace_key_case_sensitive(&mut self, key: &str, replacement: Json) -> Option<Json> {
        self.replace_key_impl(key, replacement, true)
    }

    fn replace_key_impl(
        &mut self,
        key: &str,
        replacement: Json,
        case_sensitive: bool,
    ) -> Option<Json> {
        let index = self.member_position(key, case_sensitive)?;
        match self {
            Self::Object(items) => {
                Some(std::mem::replace(&mut items[index], (key.to_owned(), replacement)).1)
            }
            _ => None,
        }
    }

    pub fn set_number(&mut self, number: f64) -> Option<f64> {
        match self {
            Self::Number(value) => {
                *value = number;
                Some(number)
            }
            _ => None,
        }
    }

    pub fn set_string(&mut self, new_value: impl Into<String>) -> bool {
        match self {
            Self::String(value) => {
                *value = new_value.into();
                true
            }
            _ => false,
        }
    }

    pub fn set_bool(&mut self, new_value: bool) -> bool {
        match self {
            Self::True | Self::False => {
                *self = Self::bool(new_value);
                true
            }
            _ => false,
        }
    }

    /// cJSON_Duplicate: a non-recursive duplicate of a container is empty.
    /// Recursive duplication returns `None` at upstream's circular/depth limit.
    pub fn duplicate(&self, recurse: bool) -> Option<Self> {
        if !recurse {
            return Some(match self {
                Self::Array(_) => Self::array(),
                Self::Object(_) => Self::object(),
                _ => self.clone(),
            });
        }
        duplicate_recursive(self, 0)
    }

    /// Recursively compare with cJSON's numeric tolerance and object-key rules.
    pub fn cjson_eq(&self, other: &Self, case_sensitive: bool) -> bool {
        use Json::*;
        if !self.is_invalid() && self.json_type() == other.json_type() && std::ptr::eq(self, other)
        {
            return true;
        }
        match (self, other) {
            (Invalid, _) | (_, Invalid) => false,
            (False, False) | (True, True) | (Null, Null) => true,
            (Number(a), Number(b)) => compare_double(*a, *b),
            (String(a), String(b)) | (Raw(a), Raw(b)) => c_prefix(a) == c_prefix(b),
            (Array(a), Array(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.cjson_eq(y, case_sensitive))
            }
            (Object(a), Object(b)) => {
                a.iter().all(|(key, value)| {
                    other
                        .get_impl(key, case_sensitive)
                        .is_some_and(|candidate| value.cjson_eq(candidate, case_sensitive))
                }) && b.iter().all(|(key, value)| {
                    self.get_impl(key, case_sensitive)
                        .is_some_and(|candidate| value.cjson_eq(candidate, case_sensitive))
                })
            }
            _ => false,
        }
    }
}

fn duplicate_recursive(value: &Json, depth: usize) -> Option<Json> {
    match value {
        Json::Array(items) => {
            if items.is_empty() {
                return Some(Json::array());
            }
            if depth >= crate::CJSON_CIRCULAR_LIMIT {
                return None;
            }
            let mut duplicate = Vec::with_capacity(items.len());
            for item in items {
                duplicate.push(duplicate_recursive(item, depth + 1)?);
            }
            Some(Json::Array(duplicate))
        }
        Json::Object(items) => {
            if items.is_empty() {
                return Some(Json::object());
            }
            if depth >= crate::CJSON_CIRCULAR_LIMIT {
                return None;
            }
            let mut duplicate = Vec::with_capacity(items.len());
            for (key, item) in items {
                duplicate.push((key.clone(), duplicate_recursive(item, depth + 1)?));
            }
            Some(Json::Object(duplicate))
        }
        _ => Some(value.clone()),
    }
}

/// cJSON's DBL_EPSILON-relative floating-point comparison.
pub fn compare_double(a: f64, b: f64) -> bool {
    let max = a.abs().max(b.abs());
    (a - b).abs() <= max * f64::EPSILON
}

pub(crate) fn c_prefix(value: &str) -> &[u8] {
    let bytes = value.as_bytes();
    &bytes[..bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len())]
}

fn key_eq(a: &str, b: &str, case_sensitive: bool) -> bool {
    let a = c_prefix(a);
    let b = c_prefix(b);
    if case_sensitive {
        a == b
    } else {
        a.eq_ignore_ascii_case(b)
    }
}

impl fmt::Display for Json {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.print_unformatted() {
            Ok(output) => formatter.write_str(&output),
            Err(_) => Err(fmt::Error),
        }
    }
}

impl From<bool> for Json {
    fn from(value: bool) -> Self {
        Self::bool(value)
    }
}
impl From<f64> for Json {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}
impl From<f32> for Json {
    fn from(value: f32) -> Self {
        Self::Number(value.into())
    }
}
impl From<i32> for Json {
    fn from(value: i32) -> Self {
        Self::Number(value.into())
    }
}
impl From<i64> for Json {
    fn from(value: i64) -> Self {
        Self::Number(value as f64)
    }
}
impl From<usize> for Json {
    fn from(value: usize) -> Self {
        Self::Number(value as f64)
    }
}
impl From<String> for Json {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}
impl From<&str> for Json {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}
impl From<Vec<Json>> for Json {
    fn from(value: Vec<Json>) -> Self {
        Self::Array(value)
    }
}
impl From<Vec<(String, Json)>> for Json {
    fn from(value: Vec<(String, Json)>) -> Self {
        Self::Object(value)
    }
}
