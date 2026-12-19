use std::collections::HashMap;

enum Token<'a> {
	Open,
	Close,
	Text(&'a str),
}

fn next_token<'a>(text: &mut &'a str) -> Option<Token<'a>> {
	loop {
		*text = text.trim_start();
		let Some(comment) = text.strip_prefix("//") else { break };
		*text = comment.find('\n').map_or("", |end| &comment[end..]);
	}

	let (token, rest) = match text.chars().next()? {
		'{' => (Token::Open, &text[1..]),
		'}' => (Token::Close, &text[1..]),
		'"' => {
			let (value, rest) = text[1..].split_once('"').unwrap_or((&text[1..], ""));
			(Token::Text(value), rest)
		}
		_ => {
			let end = text.find(|char: char| char.is_whitespace() || "{}\"".contains(char)).unwrap_or(text.len());
			(Token::Text(&text[..end]), &text[end..])
		}
	};
	*text = rest;
	Some(token)
}

pub fn parse(mut text: &str) -> HashMap<String, String> {
	let mut values = HashMap::new();
	let mut depth = 0;
	let mut key = None;
	while let Some(token) = next_token(&mut text) {
		match token {
			Token::Open => {
				depth += 1;
				key = None;
			}
			Token::Close if depth <= 1 => break,
			Token::Close => depth -= 1,
			Token::Text(value) if depth == 1 => match key.take() {
				None => key = Some(value.to_lowercase()),
				Some(key) => {
					values.entry(key).or_insert_with(|| value.to_owned());
				}
			},
			Token::Text(_) => {}
		}
	}
	values
}
