//! Embedded Inter and a bounded cache of immutable DirectWrite layouts.
use super::Align;
use anyhow::Result;
use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
};
use windows::{Win32::Graphics::DirectWrite::*, core::w};

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
struct Style {
    size: u32,
    weight: i32,
    symbol: bool,
}
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
struct Key {
    style: Style,
    align: Align,
    w: u32,
    h: u32,
}
struct Entry {
    key: Key,
    value: String,
    stamp: u64,
    layout: IDWriteTextLayout,
    width: Option<f32>,
}
struct Cache {
    formats: HashMap<Style, IDWriteTextFormat>,
    labels: Vec<Vec<Entry>>,
    stamp: u64,
}
struct Loader {
    factory: IDWriteFactory5,
    loader: IDWriteInMemoryFontFileLoader,
}
impl Drop for Loader {
    fn drop(&mut self) {
        unsafe {
            let _ = self.factory.UnregisterFontFileLoader(&self.loader);
        }
    }
}
pub(super) struct Fonts {
    cache: RefCell<Cache>,
    font: IDWriteFontCollection1,
    source: Loader,
}
impl Fonts {
    pub fn new() -> Result<Self> {
        let bytes = include_bytes!("../../assets/Inter-Regular.ttf");
        unsafe {
            let factory: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let loader = factory.CreateInMemoryFontFileLoader()?;
            factory.RegisterFontFileLoader(&loader)?;
            let source = Loader { factory, loader };
            let file = source.loader.CreateInMemoryFontFileReference(
                &source.factory,
                bytes.as_ptr().cast(),
                bytes.len() as u32,
                None,
            )?;
            let builder = source.factory.CreateFontSetBuilder()?;
            builder.AddFontFile(&file)?;
            let font = source
                .factory
                .CreateFontCollectionFromFontSet(&builder.CreateFontSet()?)?;
            let cache = Cache {
                formats: HashMap::new(),
                labels: (0..128).map(|_| vec![]).collect(),
                stamp: 0,
            };
            Ok(Self {
                font,
                source,
                cache: RefCell::new(cache),
            })
        }
    }
    fn create(&self, s: &str, key: Key, cache: &mut Cache) -> Result<Entry> {
        let f = &self.source.factory;
        let style = key.style;
        unsafe {
            if let std::collections::hash_map::Entry::Vacant(slot) = cache.formats.entry(style) {
                let font = if style.symbol {
                    w!("Segoe Fluent Icons")
                } else {
                    w!("Inter")
                };
                let collection: Option<&IDWriteFontCollection> =
                    if style.symbol { None } else { Some(&self.font) };
                let format = f.CreateTextFormat(
                    font,
                    collection,
                    DWRITE_FONT_WEIGHT(style.weight),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    f32::from_bits(style.size),
                    w!("en-US"),
                )?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                if !style.symbol
                    && let Ok(ellipsis) = f.CreateEllipsisTrimmingSign(&format)
                {
                    format.SetTrimming(
                        &DWRITE_TRIMMING {
                            granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                            ..Default::default()
                        },
                        &ellipsis,
                    )?;
                }
                slot.insert(format);
            }
            let format = &cache.formats[&style];
            let encoded: Vec<u16> = s.encode_utf16().collect();
            let layout = f.CreateTextLayout(
                &encoded,
                format,
                f32::from_bits(key.w),
                f32::from_bits(key.h),
            )?;
            match key.align {
                Align::Left => {}
                Align::Center => layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?,
                Align::Right => layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)?,
            }
            Ok(Entry {
                key,
                value: s.to_string(),
                stamp: cache.stamp,
                layout,
                width: None,
            })
        }
    }
    fn cached<T>(&self, s: &str, key: Key, read: impl FnOnce(&mut Entry) -> T) -> Option<T> {
        let mut cache = self.cache.borrow_mut();
        let mut hasher = DefaultHasher::new();
        s.hash(&mut hasher);
        key.hash(&mut hasher);
        let index = (hasher.finish() as usize) % cache.labels.len();
        cache.stamp += 1;
        let stamp = cache.stamp;
        if let Some(row) = cache.labels[index]
            .iter_mut()
            .find(|r| r.key == key && r.value == s)
        {
            row.stamp = stamp;
            return Some(read(row));
        }
        let mut fresh = self.create(s, key, &mut cache).ok()?;
        let result = read(&mut fresh);
        if s.len() <= 1024 {
            let bucket = &mut cache.labels[index];
            if bucket.len() == 4 {
                if let Some(old) = bucket.iter_mut().min_by_key(|e| e.stamp) {
                    *old = fresh
                }
            } else {
                bucket.push(fresh)
            }
        }
        Some(result)
    }
    pub fn measure(&self, s: &str, size: f32) -> f32 {
        if s.is_empty() {
            return 0.;
        }
        let style = Style {
            size: size.to_bits(),
            weight: 400,
            symbol: false,
        };
        let key = Key {
            style,
            align: Align::Left,
            w: 65535f32.to_bits(),
            h: 100f32.to_bits(),
        };
        self.cached(s, key, |row| {
            *row.width.get_or_insert_with(|| {
                let mut metrics = DWRITE_TEXT_METRICS::default();
                unsafe {
                    let _ = row.layout.GetMetrics(&mut metrics);
                }
                metrics.widthIncludingTrailingWhitespace
            })
        })
        .unwrap_or(0.)
    }
    pub fn layout(
        &self,
        s: &str,
        b: super::Rect,
        size: f32,
        align: Align,
        weight: i32,
        symbol: bool,
    ) -> Option<IDWriteTextLayout> {
        let style = Style {
            size: size.to_bits(),
            weight,
            symbol,
        };
        let key = Key {
            style,
            align,
            w: b.w.to_bits(),
            h: b.h.to_bits(),
        };
        self.cached(s, key, |e| e.layout.clone())
    }
}
