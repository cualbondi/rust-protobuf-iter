use std::convert::From;
use std::ops::Deref;

use crate::field::*;
use crate::packed::*;
use crate::value32::*;
use crate::value64::*;
use crate::varint::*;

#[derive(Debug, Eq, PartialEq, Clone)]
pub enum ParseValue<'a> {
    Value32(Value32<'a>),
    Value64(Value64<'a>),
    Varint(Varint),
    LengthDelimited(&'a [u8]),
}

const EMPTY: &[u8] = &[];

/// A value that is not length-delimited dereferences to an empty buffer.
impl<'a> Deref for ParseValue<'a> {
    type Target = &'a [u8];

    #[inline]
    fn deref(&self) -> &Self::Target {
        match self {
            ParseValue::LengthDelimited(data) => data,
            _ => &EMPTY,
        }
    }
}

impl<'a> From<ParseValue<'a>> for &'a [u8] {
    #[inline]
    fn from(input: ParseValue<'a>) -> Self {
        input.get_data()
    }
}

impl<'a> From<ParseValue<'a>> for u32 {
    #[inline]
    fn from(value: ParseValue<'a>) -> u32 {
        match value {
            ParseValue::Value32(value32) => From::from(value32),
            ParseValue::Value64(value64) => From::from(value64),
            ParseValue::Varint(varint) => From::from(varint),
            _ => 0,
        }
    }
}

impl<'a> From<ParseValue<'a>> for i32 {
    #[inline]
    fn from(value: ParseValue<'a>) -> i32 {
        match value {
            ParseValue::Value32(value32) => From::from(value32),
            ParseValue::Value64(value64) => From::from(value64),
            ParseValue::Varint(varint) => From::from(varint),
            _ => 0,
        }
    }
}

impl<'a> From<ParseValue<'a>> for u64 {
    #[inline]
    fn from(value: ParseValue<'a>) -> u64 {
        match value {
            ParseValue::Value32(value32) => From::from(value32),
            ParseValue::Value64(value64) => From::from(value64),
            ParseValue::Varint(varint) => From::from(varint),
            _ => 0,
        }
    }
}

impl<'a> From<ParseValue<'a>> for i64 {
    #[inline]
    fn from(value: ParseValue<'a>) -> i64 {
        match value {
            ParseValue::Value32(value32) => From::from(value32),
            ParseValue::Value64(value64) => From::from(value64),
            ParseValue::Varint(varint) => From::from(varint),
            _ => 0,
        }
    }
}

impl<'a> ParseValue<'a> {
    /// The buffer of a length-delimited value, or an empty one for any other value.
    #[inline]
    pub fn get_data(self) -> &'a [u8] {
        match self {
            ParseValue::LengthDelimited(data) => data,
            _ => EMPTY,
        }
    }
    #[inline]
    pub fn packed_varints<T>(self) -> PackedIter<'a, PackedVarint, T> {
        From::from(self)
    }

    #[inline]
    pub fn packed_value32s<T>(self) -> PackedIter<'a, PackedValue32, T> {
        From::from(self)
    }

    #[inline]
    pub fn packed_value64s<T>(self) -> PackedIter<'a, PackedValue64, T> {
        From::from(self)
    }
}

#[derive(PartialEq, Eq, Debug)]
pub enum ParseError {
    NotEnoughData,
    DeprecatedType,
    InvalidType,
    Unexpected,
}

pub type ParseResult<A> = Result<A, ParseError>;

#[inline]
pub fn parse_value32<'a>(data: &'a [u8]) -> ParseResult<(Value32<'a>, &'a [u8])> {
    if data.len() >= 4 {
        Ok((Value32 { data: &data[0..4] }, &data[4..]))
    } else {
        Err(ParseError::NotEnoughData)
    }
}

#[inline]
fn parse_value32_value<'a>(data: &'a [u8]) -> ParseResult<(ParseValue<'a>, &'a [u8])> {
    parse_value32(data).map(|(value32, rest)| (ParseValue::Value32(value32), rest))
}

#[inline]
pub fn parse_value64<'a>(data: &'a [u8]) -> ParseResult<(Value64<'a>, &'a [u8])> {
    if data.len() >= 8 {
        Ok((Value64 { data: &data[0..8] }, &data[8..]))
    } else {
        Err(ParseError::NotEnoughData)
    }
}

#[inline]
fn parse_value64_value<'a>(data: &'a [u8]) -> ParseResult<(ParseValue<'a>, &'a [u8])> {
    parse_value64(data).map(|(value64, rest)| (ParseValue::Value64(value64), rest))
}

/// Used by packed::PackedVarint to avoid the detour over distinguishing between ParseValue members
#[inline]
pub fn parse_varint(data: &[u8]) -> ParseResult<(Varint, &[u8])> {
    match data.split_first() {
        Some((&byte, rest)) if byte < 0x80 => Ok((Varint { value: byte as u64 }, rest)),
        _ => parse_varint_slow(data),
    }
}

fn parse_varint_slow(mut data: &[u8]) -> ParseResult<(Varint, &[u8])> {
    let mut shift = 0;
    let mut value = 0;
    while let Some((&byte, rest)) = data.split_first() {
        if shift > 63 {
            return Err(ParseError::Unexpected);
        }
        value |= ((byte & 0x7f) as u64) << shift;
        shift += 7;
        data = rest;
        if byte & 0x80 == 0 {
            return Ok((Varint { value }, data));
        }
    }
    Err(ParseError::NotEnoughData)
}

#[inline]
fn parse_varint_value<'a>(data: &'a [u8]) -> ParseResult<(ParseValue<'a>, &'a [u8])> {
    parse_varint(data).map(|(varint, rest)| (ParseValue::Varint(varint), rest))
}

#[inline]
fn parse_length_delimited_value<'a>(data: &'a [u8]) -> ParseResult<(ParseValue<'a>, &'a [u8])> {
    match parse_varint_value(data) {
        Ok((ParseValue::Varint(len), data)) => {
            let len: u64 = From::from(len);
            let len = len as usize;
            if len > data.len() {
                return Err(ParseError::NotEnoughData);
            }
            let (value, rest) = data.split_at(len);
            Ok((ParseValue::LengthDelimited(value), rest))
        }
        condition => condition,
    }
}

#[inline]
pub fn parse_field<'a>(data: &'a [u8]) -> ParseResult<(Field<'a>, &'a [u8])> {
    let (key, data) = match parse_varint_value(data) {
        Ok((ParseValue::Varint(key), data)) => {
            let key: u64 = From::from(key);
            (key, data)
        }
        Ok(_) => return Err(ParseError::Unexpected),
        Err(e) => return Err(e),
    };

    let msg_tag = (key >> 3) as u32;
    let msg_type = key & 7;

    let (value, data) = match msg_type {
        0 => parse_varint_value(data)?,
        1 => parse_value64_value(data)?,
        2 => parse_length_delimited_value(data)?,
        3 | 4 => return Err(ParseError::DeprecatedType),
        5 => parse_value32_value(data)?,
        _ => return Err(ParseError::InvalidType),
    };
    Ok((
        Field {
            tag: msg_tag,
            value,
        },
        data,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings() {
        let data = [0x12, 0x07, 0x74, 0x65, 0x73, 0x74, 0x69, 0x6e, 0x67];
        let r = parse_field(&data).unwrap();
        assert_eq!(
            r,
            (
                Field {
                    tag: 2,
                    value: ParseValue::LengthDelimited(b"testing".as_ref())
                },
                &[][..]
            )
        );
    }

    #[test]
    fn value32_value() {
        let data = [1, 2, 3, 4, 5];
        let r = super::parse_value32_value(&data).unwrap();
        assert_eq!(
            r,
            (
                ParseValue::Value32(Value32 {
                    data: &[1, 2, 3, 4]
                }),
                &[5][..]
            )
        );

        let not_enough_data = [1, 2, 3];
        assert_eq!(
            super::parse_value32_value(&not_enough_data),
            Err(ParseError::NotEnoughData)
        );
    }

    #[test]
    fn value64_value() {
        let data = [1, 2, 3, 4, 5, 6, 7, 8, 9];
        let r = super::parse_value64_value(&data).unwrap();
        assert_eq!(
            r,
            (
                ParseValue::Value64(Value64 {
                    data: &[1, 2, 3, 4, 5, 6, 7, 8]
                }),
                &[9][..]
            )
        );

        let not_enough_data = [1, 2, 3];
        assert_eq!(
            super::parse_value64_value(&not_enough_data),
            Err(ParseError::NotEnoughData)
        );
    }

    #[test]
    fn varint() {
        let data = [0x08, 0x96, 0x01];
        let r = parse_field(&data).unwrap();
        assert_eq!(
            r,
            (
                Field {
                    tag: 1,
                    value: ParseValue::Varint(Varint { value: 150 })
                },
                &[][..]
            )
        );
    }

    #[test]
    fn varint_value() {
        let data = [0b10101100, 0b00000010];
        let r = super::parse_varint_value(&data).unwrap();
        assert_eq!(r, (ParseValue::Varint(Varint { value: 300 }), &[][..]));

        let not_enough_data = [0b10101100];
        assert_eq!(
            super::parse_varint_value(&not_enough_data),
            Err(ParseError::NotEnoughData)
        );
    }

    #[test]
    fn typed() {
        let data32 = &[0x96, 0, 0, 0];
        let value32 = ParseValue::Value32(Value32 { data: data32 });
        assert_eq!(150u32, u32::from(value32.clone()));
        assert_eq!(150i32, i32::from(value32.clone()));
        assert_eq!(150u64, u64::from(value32.clone()));
        assert_eq!(150i64, i64::from(value32.clone()));

        let data64 = &[0x96, 0, 0, 0, 0, 0, 0, 0];
        let value64 = ParseValue::Value64(Value64 { data: data64 });
        assert_eq!(150u32, u32::from(value64.clone()));
        assert_eq!(150i32, i32::from(value64.clone()));
        assert_eq!(150u64, u64::from(value64.clone()));
        assert_eq!(150i64, i64::from(value64.clone()));

        let varint = ParseValue::Varint(Varint { value: 150 });
        assert_eq!(150u32, u32::from(varint.clone()));
        assert_eq!(75i32, i32::from(varint.clone()));
        assert_eq!(150u64, u64::from(varint.clone()));
        assert_eq!(75i64, i64::from(varint.clone()));
    }

    #[test]
    fn typed_buffer() {
        let delimited: ParseValue<'static> = ParseValue::LengthDelimited(b"testing");
        let value: &'static [u8] = From::from(delimited);
        assert_eq!(b"testing", value);
    }

    const PACKED_VARINTS: &'static [u8] = &[0x22, 0x06, 0x03, 0x8E, 0x02, 0x9E, 0xA7, 0x05];

    #[test]
    fn packed_varints() {
        match parse_field(&PACKED_VARINTS) {
            Ok((field, rest)) => {
                assert_eq!(field.tag, 4);
                assert_eq!(
                    vec![3, 270, 86942],
                    field.value.packed_varints().collect::<Vec<u32>>()
                );
                assert_eq!(rest.len(), 0);
            }
            _ => {
                assert!(false);
            }
        }
    }

    #[test]
    fn deprecated_value() {
        // field 1 with wire types 3 and 4 (groups)
        assert_eq!(parse_field(&[0x0b, 1]), Err(ParseError::DeprecatedType));
        assert_eq!(parse_field(&[0x0c, 1]), Err(ParseError::DeprecatedType));
    }

    #[test]
    fn invalid_type() {
        // field 1 with wire types 6 and 7
        assert_eq!(parse_field(&[0x0e, 1]), Err(ParseError::InvalidType));
        assert_eq!(parse_field(&[0x0f, 1]), Err(ParseError::InvalidType));
    }

    #[test]
    fn truncated_length_delimited() {
        // announces 7 bytes, has 2
        assert_eq!(
            parse_field(&[0x12, 0x07, 0x74, 0x65]),
            Err(ParseError::NotEnoughData)
        );
    }

    #[test]
    fn overlong_varint() {
        assert_eq!(parse_varint(&[0xff; 11]), Err(ParseError::Unexpected));
        assert_eq!(
            parse_varint(&[0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01]),
            Ok((Varint { value: u64::MAX }, &[][..]))
        );
    }

    #[test]
    fn data_of_a_value_that_is_not_length_delimited() {
        let (field, _) = parse_field(&[0x08, 0x96, 0x01]).unwrap();
        assert!(field.value.is_empty());
        assert!(field.value.get_data().is_empty());
    }
}
