//! Just enough of Python's pickle format to read a PyTorch state dict (`torch.save(model.state_dict())`): a
//! dictionary from names to tensors, where each tensor points into a storage saved beside the pickle. Like
//! `torch.load(weights_only=True)`, it builds no Python objects and runs nothing: anything that isn't plain data,
//! a dictionary, or a tensor is kept as an opaque value, and unknown opcodes are an error.

use std::collections::HashMap;

/// A value from the pickle.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Bytes(Vec<u8>),
    Tuple(Vec<Val>),
    List(Vec<Val>),
    Dict(Vec<(Val, Val)>),
    /// A class or function by name (`module`, `name`), not looked up.
    Global(String, String),
    /// A storage saved as `data/<key>` in the archive, of a type like `FloatStorage`.
    Storage {
        kind: String,
        key: String,
    },
    Tensor(TensorRef),
    /// Something built by a call this reader doesn't know: kept, never used.
    Opaque,
}

/// Where a tensor's numbers are: a slice of a storage, in elements, with strides.
#[derive(Clone, Debug, PartialEq)]
pub struct TensorRef {
    pub kind: String,
    pub key: String,
    pub offset: usize,
    pub shape: Vec<usize>,
    pub stride: Vec<usize>,
}

/// Read a pickle and return the object it holds.
pub fn load(data: &[u8]) -> Result<Val, String> {
    let mut r = Reader { data, at: 0 };
    let mut stack: Vec<Val> = Vec::new();
    let mut marks: Vec<usize> = Vec::new();
    let mut memo: HashMap<u64, Val> = HashMap::new();
    loop {
        let op = r.u8()?;
        match op {
            0x80 => {
                r.u8()?; // PROTO
            }
            0x95 => {
                r.take(8)?; // FRAME
            }
            b'.' => return stack.pop().ok_or("empty stack at STOP".into()),
            b'(' => marks.push(stack.len()),
            b'N' => stack.push(Val::None),
            0x88 => stack.push(Val::Bool(true)),
            0x89 => stack.push(Val::Bool(false)),
            b'J' => stack.push(Val::Int(i64::from(i32::from_le_bytes(r.array()?)))),
            b'K' => stack.push(Val::Int(i64::from(r.u8()?))),
            b'M' => stack.push(Val::Int(i64::from(u16::from_le_bytes(r.array()?)))),
            0x8a => {
                // LONG1: little-endian two's complement
                let n = r.u8()? as usize;
                let b = r.take(n)?;
                if n > 8 {
                    return Err("integer too big".into());
                }
                let mut v: i64 = 0;
                for (i, &x) in b.iter().enumerate() {
                    v |= i64::from(x) << (8 * i);
                }
                if n > 0 && n < 8 && b[n - 1] & 0x80 != 0 {
                    v -= 1 << (8 * n);
                }
                stack.push(Val::Int(v));
            }
            b'G' => stack.push(Val::Float(f64::from_be_bytes(r.array()?))),
            b'X' => {
                let n = u32::from_le_bytes(r.array()?) as usize;
                stack.push(Val::Str(r.string(n)?));
            }
            0x8c => {
                let n = r.u8()? as usize;
                stack.push(Val::Str(r.string(n)?));
            }
            0x8d => {
                let n = u64::from_le_bytes(r.array()?) as usize;
                stack.push(Val::Str(r.string(n)?));
            }
            b'U' => {
                let n = r.u8()? as usize;
                stack.push(Val::Str(r.string(n)?));
            }
            b'T' => {
                let n = u32::from_le_bytes(r.array()?) as usize;
                stack.push(Val::Str(r.string(n)?));
            }
            b'C' => {
                let n = r.u8()? as usize;
                stack.push(Val::Bytes(r.take(n)?.to_vec()));
            }
            b'B' => {
                let n = u32::from_le_bytes(r.array()?) as usize;
                stack.push(Val::Bytes(r.take(n)?.to_vec()));
            }
            0x8e => {
                let n = u64::from_le_bytes(r.array()?) as usize;
                stack.push(Val::Bytes(r.take(n)?.to_vec()));
            }
            b')' => stack.push(Val::Tuple(vec![])),
            b']' => stack.push(Val::List(vec![])),
            b'}' => stack.push(Val::Dict(vec![])),
            0x8f => stack.push(Val::List(vec![])), // EMPTY_SET, kept as a list
            b't' => {
                let items = pop_mark(&mut stack, &mut marks)?;
                stack.push(Val::Tuple(items));
            }
            0x85..=0x87 => {
                let n = (op - 0x84) as usize;
                if stack.len() < n {
                    return Err("stack underflow".into());
                }
                let items = stack.split_off(stack.len() - n);
                stack.push(Val::Tuple(items));
            }
            b'l' => {
                let items = pop_mark(&mut stack, &mut marks)?;
                stack.push(Val::List(items));
            }
            b'd' => {
                let items = pop_mark(&mut stack, &mut marks)?;
                stack.push(Val::Dict(pairs(items)?));
            }
            b'a' => {
                let v = pop(&mut stack)?;
                if let Some(Val::List(l)) = stack.last_mut() {
                    l.push(v);
                }
            }
            b'e' | 0x90 => {
                let items = pop_mark(&mut stack, &mut marks)?;
                if let Some(Val::List(l)) = stack.last_mut() {
                    l.extend(items);
                }
            }
            b's' => {
                let v = pop(&mut stack)?;
                let k = pop(&mut stack)?;
                if let Some(Val::Dict(d)) = stack.last_mut() {
                    d.push((k, v));
                }
            }
            b'u' => {
                let items = pop_mark(&mut stack, &mut marks)?;
                let items = pairs(items)?;
                if let Some(Val::Dict(d)) = stack.last_mut() {
                    d.extend(items);
                }
            }
            b'q' => {
                let i = u64::from(r.u8()?);
                memo.insert(i, stack.last().cloned().ok_or("memo of nothing")?);
            }
            b'r' => {
                let i = u64::from(u32::from_le_bytes(r.array()?));
                memo.insert(i, stack.last().cloned().ok_or("memo of nothing")?);
            }
            0x94 => {
                let i = memo.len() as u64;
                memo.insert(i, stack.last().cloned().ok_or("memo of nothing")?);
            }
            b'h' => {
                let i = u64::from(r.u8()?);
                stack.push(memo.get(&i).cloned().ok_or("unknown memo")?);
            }
            b'j' => {
                let i = u64::from(u32::from_le_bytes(r.array()?));
                stack.push(memo.get(&i).cloned().ok_or("unknown memo")?);
            }
            b'c' => {
                let module = r.line()?;
                let name = r.line()?;
                stack.push(Val::Global(module, name));
            }
            0x93 => {
                let name = pop(&mut stack)?;
                let module = pop(&mut stack)?;
                match (module, name) {
                    (Val::Str(m), Val::Str(n)) => stack.push(Val::Global(m, n)),
                    _ => return Err("STACK_GLOBAL without names".into()),
                }
            }
            b'Q' => {
                let pid = pop(&mut stack)?;
                stack.push(storage(pid)?);
            }
            b'R' => {
                let args = pop(&mut stack)?;
                let f = pop(&mut stack)?;
                stack.push(call(f, args)?);
            }
            0x81 => {
                // NEWOBJ: cls.__new__(cls, *args), nothing we need
                pop(&mut stack)?;
                pop(&mut stack)?;
                stack.push(Val::Opaque);
            }
            0x92 => {
                pop(&mut stack)?;
                pop(&mut stack)?;
                pop(&mut stack)?;
                stack.push(Val::Opaque);
            }
            b'b' => {
                // BUILD: object attributes (an OrderedDict's `_metadata`), not needed
                pop(&mut stack)?;
            }
            _ => return Err(format!("unsupported pickle opcode 0x{op:02x} at byte {}", r.at - 1)),
        }
    }
}

fn pop(stack: &mut Vec<Val>) -> Result<Val, String> {
    stack.pop().ok_or_else(|| "stack underflow".into())
}

fn pop_mark(stack: &mut Vec<Val>, marks: &mut Vec<usize>) -> Result<Vec<Val>, String> {
    let m = marks.pop().ok_or("no mark")?;
    if m > stack.len() {
        return Err("mark past the stack".into());
    }
    Ok(stack.split_off(m))
}

fn pairs(items: Vec<Val>) -> Result<Vec<(Val, Val)>, String> {
    if !items.len().is_multiple_of(2) {
        return Err("odd number of dict items".into());
    }
    let mut out = Vec::with_capacity(items.len() / 2);
    let mut it = items.into_iter();
    while let (Some(k), Some(v)) = (it.next(), it.next()) {
        out.push((k, v));
    }
    Ok(out)
}

/// A persistent id: `('storage', torch.FloatStorage, '0', 'cpu', numel)`.
fn storage(pid: Val) -> Result<Val, String> {
    let Val::Tuple(t) = pid else { return Err("persistent id is not a tuple".into()) };
    match t.as_slice() {
        [Val::Str(tag), Val::Global(_, kind), Val::Str(key), ..] if tag == "storage" => {
            Ok(Val::Storage { kind: kind.clone(), key: key.clone() })
        }
        _ => Err("unknown persistent id".into()),
    }
}

fn usizes(v: &Val) -> Result<Vec<usize>, String> {
    match v {
        Val::Tuple(t) | Val::List(t) => t
            .iter()
            .map(|x| match x {
                Val::Int(i) if *i >= 0 => Ok(*i as usize),
                _ => Err("not a size".to_string()),
            })
            .collect(),
        _ => Err("not a size tuple".into()),
    }
}

/// The calls a state dict makes: rebuilding tensors and parameters, and making an `OrderedDict`.
fn call(f: Val, args: Val) -> Result<Val, String> {
    let Val::Global(module, name) = &f else { return Ok(Val::Opaque) };
    let Val::Tuple(a) = args else { return Ok(Val::Opaque) };
    match (module.as_str(), name.as_str()) {
        ("torch._utils", "_rebuild_tensor_v2" | "_rebuild_tensor") => {
            let [Val::Storage { kind, key }, Val::Int(offset), size, stride, ..] = a.as_slice() else {
                return Err("unexpected tensor arguments".into());
            };
            Ok(Val::Tensor(TensorRef {
                kind: kind.clone(),
                key: key.clone(),
                offset: usize::try_from(*offset).map_err(|_| "negative offset")?,
                shape: usizes(size)?,
                stride: usizes(stride)?,
            }))
        }
        ("torch._utils", "_rebuild_parameter" | "_rebuild_parameter_with_state") => {
            a.into_iter().next().ok_or_else(|| "parameter without a tensor".into())
        }
        ("collections", "OrderedDict") | ("builtins", "dict") => Ok(Val::Dict(vec![])),
        _ => Ok(Val::Opaque),
    }
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.data.len()).ok_or("pickle ends early")?;
        let s = &self.data[self.at..end];
        self.at = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        Ok(self.take(N)?.try_into().expect("length"))
    }

    fn string(&mut self, n: usize) -> Result<String, String> {
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "string is not UTF-8".into())
    }

    fn line(&mut self) -> Result<String, String> {
        let rest = &self.data[self.at..];
        let n = rest.iter().position(|&b| b == b'\n').ok_or("unterminated line")?;
        let s = self.string(n)?;
        self.at += 1;
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `torch.save` of `OrderedDict(w=tensor([[1., 2.], [3., 4.]]), n=tensor(5))`, protocol 2, as PyTorch writes
    /// it: a reduce of OrderedDict, then SETITEMS of names and `_rebuild_tensor_v2` calls.
    fn state_dict_pickle() -> Vec<u8> {
        let mut p = vec![0x80, 2];
        p.extend(b"ccollections\nOrderedDict\nq\x00)Rq\x01(");
        // "w": _rebuild_tensor_v2(('storage', torch.FloatStorage, '0', 'cpu', 4), 0, (2, 2), (2, 1), False, {})
        p.extend(b"X\x01\x00\x00\x00w");
        p.extend(b"ctorch._utils\n_rebuild_tensor_v2\nq\x02(");
        p.extend(b"(X\x07\x00\x00\x00storageq\x03ctorch\nFloatStorage\nq\x04X\x01\x00\x00\x000X\x03\x00\x00\x00cpuK\x04tq\x05Q");
        p.extend(b"K\x00K\x02K\x02\x86K\x02K\x01\x86\x89}tR");
        // "n": the same call (from the memo), a LongStorage, a 0-d tensor
        p.extend(b"X\x01\x00\x00\x00n");
        p.extend(b"h\x02(");
        p.extend(b"(h\x03ctorch\nLongStorage\nX\x01\x00\x00\x001h\x03K\x01tQ");
        p.extend(b"K\x00)))\x89}tR");
        p.extend(b"u}bq\x06.");
        // the last BUILD gives the dict its (empty) attributes
        p
    }

    #[test]
    fn reads_a_state_dict() {
        let v = load(&state_dict_pickle()).unwrap();
        let Val::Dict(d) = v else { panic!("not a dict: {v:?}") };
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].0, Val::Str("w".into()));
        assert_eq!(
            d[0].1,
            Val::Tensor(TensorRef {
                kind: "FloatStorage".into(),
                key: "0".into(),
                offset: 0,
                shape: vec![2, 2],
                stride: vec![2, 1]
            })
        );
        let Val::Tensor(n) = &d[1].1 else { panic!() };
        assert_eq!((n.kind.as_str(), n.key.as_str(), n.shape.len()), ("LongStorage", "1", 0));
    }

    #[test]
    fn rejects_what_it_does_not_know() {
        assert!(load(b"\x80\x02\xff.").is_err());
        assert!(load(b"\x80\x02").is_err());
        assert!(load(b"\x80\x02t.").is_err());
    }

    #[test]
    fn negative_and_big_integers() {
        assert_eq!(load(b"\x8a\x01\xff.").unwrap(), Val::Int(-1));
        assert_eq!(load(b"\x8a\x02\x00\x01.").unwrap(), Val::Int(256));
        assert_eq!(load(b"J\xfe\xff\xff\xff.").unwrap(), Val::Int(-2));
    }
}
