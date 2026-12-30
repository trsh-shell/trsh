use crate::Source;

/// A position in the source. Every offset it hands out lies on a char boundary, because the
/// lexer only stops at ASCII bytes or steps over whole chars.
/// The next line with content, past blank and comment-only lines.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ContentLine {
    /// Bytes from the cursor to the line's start.
    pub(crate) offset: u32,
    /// The line's leading blanks.
    pub(crate) indent: u32,
}

pub(crate) struct Cursor<'s> {
    src: &'s str,
    pos: usize,
}

pub(crate) fn is_ident_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

pub(crate) fn is_ident_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

pub(crate) fn is_blank(byte: u8) -> bool {
    byte == b' ' || byte == b'\t'
}

/// Bytes that end a word wherever they appear and start an operator (or an error, for `&` and
/// `;`). Digits only start an fd redirect at the start of a word, so `a2>b` is `a2` then `>b`.
pub(crate) fn is_operator_start(byte: u8) -> bool {
    matches!(byte, b'|' | b'>' | b'<' | b'&' | b';')
}

impl<'s> Cursor<'s> {
    pub(crate) fn new(src: Source<'s>) -> Self {
        Self {
            src: src.text(),
            pos: 0,
        }
    }

    /// Fits in a `u32`, since the source does.
    pub(crate) fn pos(&self) -> u32 {
        self.pos as u32
    }

    pub(crate) fn advance(&mut self, len: u32) {
        self.pos += len as usize;
    }

    pub(crate) fn on_char_boundary(&self) -> bool {
        self.src.is_char_boundary(self.pos)
    }

    pub(crate) fn is_char_boundary(&self, pos: u32) -> bool {
        self.src.is_char_boundary(pos as usize)
    }

    pub(crate) fn peek(&self) -> Option<u8> {
        self.peek_at(0)
    }

    pub(crate) fn peek_at(&self, offset: u32) -> Option<u8> {
        self.src.as_bytes().get(self.pos + offset as usize).copied()
    }

    pub(crate) fn at(&self, text: &str) -> bool {
        self.src[self.pos..].starts_with(text)
    }

    /// The source from here on.
    pub(crate) fn rest(&self) -> &'s str {
        &self.src[self.pos..]
    }

    pub(crate) fn text(&self, len: u32) -> &'s str {
        self.slice(0, len)
    }

    /// The `len` bytes starting `offset` bytes ahead.
    pub(crate) fn slice(&self, offset: u32, len: u32) -> &'s str {
        let start = self.pos + offset as usize;
        &self.src[start..start + len as usize]
    }

    /// The char starting `offset` bytes ahead. The caller has checked there is one.
    pub(crate) fn char_at(&self, offset: u32) -> char {
        self.src[self.pos + offset as usize..]
            .chars()
            .next()
            .expect("caller checked the cursor isn't at end of input")
    }

    /// The length of a line break (`\n` or `\r\n`) starting `offset` bytes ahead.
    pub(crate) fn newline_len_at(&self, offset: u32) -> Option<u32> {
        match (self.peek_at(offset), self.peek_at(offset + 1)) {
            (Some(b'\n'), _) => Some(1),
            (Some(b'\r'), Some(b'\n')) => Some(2),
            _ => None,
        }
    }

    pub(crate) fn newline_len(&self) -> Option<u32> {
        self.newline_len_at(0)
    }

    /// The length of `\` followed by a line break, starting `offset` bytes ahead.
    pub(crate) fn line_cont_len_at(&self, offset: u32) -> Option<u32> {
        match self.peek_at(offset) {
            Some(b'\\') => self.newline_len_at(offset + 1).map(|len| len + 1),
            _ => None,
        }
    }

    pub(crate) fn line_cont_len(&self) -> Option<u32> {
        self.line_cont_len_at(0)
    }

    /// Whether a command word ends `offset` bytes ahead, in a frame that `closer` closes (`)`
    /// inside `$(`): at a blank, a line break, an operator, the end of input or `closer`. This
    /// is the one definition of a word's end. A line continuation doesn't end a word: the word
    /// goes on after it, as in bash.
    pub(crate) fn word_ends_at(&self, offset: u32, closer: Option<u8>) -> bool {
        let mut offset = offset;
        while let Some(len) = self.line_cont_len_at(offset) {
            offset += len;
        }
        match self.peek_at(offset) {
            None => true,
            Some(byte) => {
                is_blank(byte)
                    || is_operator_start(byte)
                    || Some(byte) == closer
                    || self.newline_len_at(offset).is_some()
            }
        }
    }

    /// The number of bytes from `offset` on that satisfy `pred`.
    pub(crate) fn len_while(&self, offset: u32, pred: impl Fn(u8) -> bool) -> u32 {
        let start = self.pos + offset as usize;
        let rest = self.src.as_bytes().get(start..).unwrap_or_default();
        rest.iter().take_while(|&&byte| pred(byte)).count() as u32
    }

    /// The number of bytes from `offset` until a byte for which `stop` holds, a line break or the
    /// end of input.
    pub(crate) fn len_until(&self, offset: u32, stop: impl Fn(u8) -> bool) -> u32 {
        let mut len = offset;
        while let Some(byte) = self.peek_at(len) {
            if stop(byte) || self.newline_len_at(len).is_some() {
                break;
            }
            len += 1;
        }
        len - offset
    }

    pub(crate) fn line_rest_len(&self) -> u32 {
        self.len_until(0, |_| false)
    }

    /// The length of a name (`[A-Za-z_][A-Za-z0-9_]*`) starting `offset` bytes ahead, or 0.
    pub(crate) fn ident_len_at(&self, offset: u32) -> u32 {
        match self.peek_at(offset) {
            Some(byte) if is_ident_start(byte) => 1 + self.len_while(offset + 1, is_ident_continue),
            _ => 0,
        }
    }

    pub(crate) fn ident_len(&self) -> u32 {
        self.ident_len_at(0)
    }

    /// Looks past blank, comment-only and empty continued lines, starting `offset` bytes ahead
    /// at the start of a line, for the next line with content. `None` at the end of input.
    pub(crate) fn next_content_line(&self, offset: u32) -> Option<ContentLine> {
        let mut offset = offset;
        loop {
            let indent = self.len_while(offset, is_blank);
            let after = offset + indent;
            if let Some(line_end) = self
                .newline_len_at(after)
                .or_else(|| self.line_cont_len_at(after))
            {
                offset = after + line_end;
                continue;
            }
            match self.peek_at(after) {
                None => return None,
                Some(b'#') => {
                    let comment = self.len_until(after, |_| false);
                    offset = after + comment + self.newline_len_at(after + comment)?;
                }
                Some(_) => return Some(ContentLine { offset, indent }),
            }
        }
    }

    pub(crate) fn blank_len(&self) -> u32 {
        self.len_while(0, is_blank)
    }
}
