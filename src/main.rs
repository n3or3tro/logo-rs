/*
A parser and runtime for a specific dialect of the Logo programming language.

Written fairly quick and dirty with the intention to clean up the code later.

Got bored once it was working and now don't want clean it up, so enjoy the quick
and dirty-ness :)
*/

#![allow(non_camel_case_types)]
use core::{fmt, panic};
use phf::phf_map;
use std::{collections::HashMap, env, fs, vec};
use unsvg::{COLORS, Image, get_end_coordinates};

#[derive(Debug)]
struct Procedure_State {
    argument_names: Vec<String>,
    statements: Vec<Token>,
}

struct Interpreter_State {
    pen_pos: [f32; 2],
    pen_down: bool,
    color: f32,
    angle: f32,
    image: Image,
    variables: HashMap<String, Terminal_Value>,
    procedures: HashMap<String, Procedure_State>,
}

impl fmt::Display for Interpreter_State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "pos: [{}, {}], down: {}, color: {}, angle: {}",
            self.pen_pos[0], self.pen_pos[1], self.pen_down, self.color, self.angle
        )
    }
}

#[derive(Debug, Clone)]
enum Query_Type {
    XCOR,
    YCOR,
    COLOR,
    HEADING,
}

#[derive(Debug, Clone)]
enum Operator {
    EQ,
    NE,
    GT,
    LT,
    AND,
    OR,
    PLUS,
    MINUS,
    MULTIPLY,
    DIVIDE,
}

// Ultimately when evaluating higher level expressions, you only ever end up
// with bool or f32.
#[derive(Debug, Copy, Clone)]
enum Terminal_Value {
    Float(f32),
    Boolean(bool),
}

// Kind of 'intermediate values' you can come across while parsing.
#[derive(Debug, Clone)]
enum Logo_Value {
    Variable(String),
    Query(Query_Type),
    Numerical(f32),
    Boolean(bool),
    Math_Expression(Operator, Box<Logo_Value>, Box<Logo_Value>),
}

#[derive(Debug, Clone)]
enum Token {
    PENUP,
    PENDOWN,
    FORWARD(Logo_Value),
    BACK(Logo_Value),
    LEFT(Logo_Value),
    RIGHT(Logo_Value),
    SETPENCOLOR(Logo_Value),
    TURN(Logo_Value),
    SETHEADING(Logo_Value),
    SETX(Logo_Value),
    SETY(Logo_Value),
    MAKE(String, Logo_Value),
    ADDASSIGN(String, Logo_Value),
    IF(Logo_Value, Vec<Token>),
    WHILE(Logo_Value, Vec<Token>),
    PROC(String, Vec<String>), // (proc name, argument names, statements)
    PROC_CALL(String, Vec<Logo_Value>), // (proc name, passed in values).
    NOOP,
}

static OP_MAP: phf::Map<&'static str, Operator> = phf_map! {
    "EQ"  => Operator::EQ,
    "NE"  => Operator::NE,
    "GT"  => Operator::GT,
    "LT"  => Operator::LT,
    "AND" => Operator::AND,
    "OR"  => Operator::OR,
    "+"   => Operator::PLUS,
    "-"   => Operator::MINUS,
    "*"   => Operator::MULTIPLY,
    "/"   => Operator::DIVIDE,
};

fn main() {
    let mut args = env::args();
    args.next(); // Burn first arg.
    let file_path = args.next().unwrap();
    let file_contents = match fs::read_to_string(&file_path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Failed to open {file_path}");
            panic!("Got err: {e}");
        }
    };
    let mut state = Interpreter_State {
        angle: 0.0,
        pen_down: false,
        pen_pos: [200.0, 200.0],
        color: 7.0,
        image: Image::new(400, 400),
        variables: HashMap::<String, Terminal_Value>::new(),
        procedures: HashMap::<String, Procedure_State>::new(),
    };

    let tokens = parse_out_tokens(
        &mut state,
        &file_contents.split("\n").collect::<Vec<&str>>(),
        &mut 0,
    );
    println!("tokens after parsing");
    for token in &tokens {
        println!("{:#?}", token)
    }
    println!("{:#?}", state.procedures);

    let execute = true;
    if execute {
        execute_tokens(&tokens, &mut state);

        let hehe = file_path.split("\\").collect::<Vec<&str>>();
        let path_without_extension = hehe[hehe.len() - 1].strip_suffix(".lg").unwrap();
        let save_result = state
            .image
            .save_png(format!("output-images/{path_without_extension}.png"));
        match save_result {
            Ok(ok) => println!("{ok:?}"),
            Err(e) => panic!("{e}"),
        }
    }
}

fn parse_out_token(state: &mut Interpreter_State, line: &str) -> Token {
    let line_tokens: Vec<&str> = line.split(" ").collect();
    let token = line_tokens[0].trim();
    return match token {
        "END" => {
            // This should never be passed into this function, it's always consumed in the specific
            // proc parsing code.
            panic!("Found token 'END' without corresponding 'TO'");
        }
        "TO" => {
            let proc_name = line_tokens[1].to_string();
            let mut proc_args: Vec<String> = vec![];
            if line_tokens.len() > 2 {
                for arg in line_tokens[2..].iter() {
                    proc_args.push(arg.to_string());
                }
            }
            Token::PROC(proc_name, proc_args)
        }
        "PENUP" => Token::PENUP,
        "PENDOWN" => Token::PENDOWN,
        "FORWARD" => {
            let value = parse_logo_value(line_tokens.as_slice(), &mut 1);
            Token::FORWARD(value)
        }
        "BACK" => {
            let value = parse_logo_value(line_tokens.as_slice(), &mut 1);
            Token::BACK(value)
        }
        "LEFT" => {
            let value = parse_logo_value(line_tokens.as_slice(), &mut 1);
            Token::LEFT(value)
        }
        "RIGHT" => {
            let value = parse_logo_value(line_tokens.as_slice(), &mut 1);
            Token::RIGHT(value)
        }
        "SETPENCOLOR" => {
            let value = parse_logo_value(line_tokens.as_slice(), &mut 1);
            Token::SETPENCOLOR(value)
        }
        "TURN" => {
            let value = parse_logo_value(line_tokens.as_slice(), &mut 1);
            Token::TURN(value)
        }
        "SETHEADING" => {
            let value = parse_logo_value(line_tokens.as_slice(), &mut 1);
            Token::SETHEADING(value)
        }
        "SETX" => {
            let value = parse_logo_value(line_tokens.as_slice(), &mut 1);
            Token::SETX(value)
        }
        "SETY" => {
            let value = parse_logo_value(line_tokens.as_slice(), &mut 1);
            Token::SETY(value)
        }
        "MAKE" => {
            let value = parse_logo_value(&line_tokens, &mut 2);
            let var_name = line.split(" ").collect::<Vec<&str>>()[1]
                .trim()
                .strip_prefix("\"")
                .unwrap()
                .to_string();
            Token::MAKE(var_name.clone(), value)
        }
        "IF" => {
            let value = parse_logo_value(&line_tokens, &mut 1);
            Token::IF(value, vec![])
        }
        "WHILE" => {
            let value = parse_logo_value(&line_tokens, &mut 1);
            Token::WHILE(value, vec![])
        }
        "ADDASSIGN" => {
            let value = parse_logo_value(&line_tokens, &mut 2);
            let var_name = line.split(" ").collect::<Vec<&str>>()[1]
                .trim()
                .strip_prefix("\"")
                .unwrap()
                .to_string();
            Token::ADDASSIGN(var_name, value)
        }
        other => {
            // Check if first word is the name of a function
            match state.procedures.get(other) {
                Some(proc_state) => {
                    // Collect arguments.
                    let mut passed_args: Vec<Logo_Value> = vec![];
                    let mut idx = 0;
                    while idx < line_tokens.len() - 1 {
                        let token = parse_logo_value(&line_tokens[1..], &mut idx);
                        passed_args.push(token);
                    }
                    if passed_args.len() != proc_state.argument_names.len() {
                        panic!(
                            "{} takes {} args but it was called with {} args",
                            other,
                            proc_state.argument_names.len(),
                            passed_args.len()
                        );
                    }
                    Token::PROC_CALL(other.to_string(), passed_args)
                }
                None => {
                    // Check if we're trying to lookup a variable name. This might fuck up scoping stuff though.
                    // match state.variables.get(other) {
                    //     Some(var_state) => todo!(),
                    //     None => {}
                    // }
                    println!("Don't know how to convert string '{token}' into a token");
                    Token::NOOP
                }
            }
        }
    };
}

fn parse_if_while(
    state: &mut Interpreter_State,
    lines: &[&str],
    line_index: &mut usize,
    commands: &mut Vec<Token>,
) {
    while *line_index < lines.len() {
        let next_line = lines[*line_index].trim();
        if next_line == "]" {
            *line_index += 1;
            return;
        }
        // Aka we reached the end of the file
        if *line_index == lines.len() - 1 {
            panic!("Reached the end of the file without finding the closing ']' the IF statement")
        }

        if next_line.len() == 0 {
            *line_index += 1;
            continue;
        }

        *line_index += 1;
        let next_token = parse_out_token(state, next_line);
        let final_token = match next_token {
            Token::WHILE(logo_value, _) => {
                let mut inner_commands: Vec<Token> = vec![];
                parse_if_while(state, lines, line_index, &mut inner_commands);
                Token::WHILE(logo_value, inner_commands)
            }
            Token::IF(logo_value, _) => {
                let mut inner_commands: Vec<Token> = vec![];
                parse_if_while(state, lines, line_index, &mut inner_commands);
                Token::IF(logo_value, inner_commands)
            }
            other => other,
        };
        commands.push(final_token);
    }
    panic!("Reached end of file when parsing IF / WHILE condition and didn't find closing ']'");
}

fn parse_out_tokens(
    state: &mut Interpreter_State,
    lines: &[&str],
    line_index: &mut usize,
) -> Vec<Token> {
    let mut tokens = Vec::<Token>::new();
    while *line_index < lines.len() {
        let line = lines[*line_index].trim();
        // Skip comments.
        if line.starts_with("//") || line.len() == 0 {
            *line_index += 1;
            continue;
        }
        let token = parse_out_token(state, line);
        let new_token: Token = match token {
            Token::IF(logo_value, mut commands) => {
                *line_index += 1;
                parse_if_while(state, lines, line_index, &mut commands);
                Token::IF(logo_value, commands)
            }
            Token::WHILE(logo_value, mut commands) => {
                *line_index += 1;
                parse_if_while(state, lines, line_index, &mut commands);
                Token::WHILE(logo_value, commands)
            }
            Token::PROC(name, args) => {
                *line_index += 1;
                let line_proc_start = *line_index;
                let mut line_proc_end = line_proc_start;
                let mut found_end = false;
                loop {
                    let next_line = lines[line_proc_end].trim();
                    if next_line == "END" {
                        found_end = true;
                        break;
                    }
                    line_proc_end += 1;
                }
                if *line_index == lines.len() - 1 && !found_end {
                    panic!("Reached EOF and didn't find closing END to close proc definition");
                }
                // At this point line_index should == last line of function
                let proc_tokens =
                    parse_out_tokens(state, &lines[line_proc_start..line_proc_end], &mut 0);
                *line_index = line_proc_end + 1;
                let new_proc = Procedure_State {
                    argument_names: args,
                    statements: proc_tokens,
                };
                state.procedures.insert(name, new_proc);
                Token::NOOP
            }
            other => other,
        };
        tokens.push(new_token);
        *line_index += 1;
    }
    return tokens;
}

fn execute_tokens(tokens: &Vec<Token>, state: &mut Interpreter_State) {
    for token in tokens {
        match token {
            Token::PROC(_, _) => {
                // We dont actually do anything when we see PROC token in execution pipeline. It's only
                // used further up in the parsing pipeline. It's the token that's returned when we see a line
                // that starts defining a proc.
            }
            Token::PROC_CALL(name, passed_in_args) => {
                // Need to deal with assigning passed in values to argument use inside the proc.
                let proc = match state.procedures.get(name) {
                    Some(p) => p,
                    None => {
                        panic!("Tried to call function '{name}' but '{name}' hasn't been defined.")
                    }
                };

                // Since we parse variables in a previous pass to this execution pass, we need to copy
                // whatever
                let mut proc_variable_state: HashMap<String, Terminal_Value> = Default::default();
                for (i, arg_name) in proc.argument_names.iter().enumerate() {
                    let var_entry = get_terminal_value_from_logo_value(state, &passed_in_args[i]);
                    if arg_name.starts_with("\"") {
                        proc_variable_state.insert(arg_name[1..].to_string(), var_entry);
                    } else {
                        panic!("Tried to call '{name}' without \"<value> '{arg_name}'")
                    }
                }
                // Could do this more nicely via references, but ceebs for the lifetime annotations.
                let mut proc_state = Interpreter_State {
                    angle: state.angle,
                    color: state.color,
                    image: state.image.clone(),
                    pen_down: state.pen_down,
                    pen_pos: state.pen_pos,
                    // not sure if I need to pass in procedures, depends if functions can call other
                    // functions.
                    procedures: HashMap::new(),
                    variables: proc_variable_state,
                };
                execute_tokens(&proc.statements, &mut proc_state);

                // Reflect relevant state changes that happened inside the proc, back to the global state.
                state.angle = proc_state.angle;
                state.color = proc_state.color;
                state.image = proc_state.image.clone();
                state.pen_down = proc_state.pen_down;
                state.pen_pos = proc_state.pen_pos;
            }
            Token::PENUP => state.pen_down = false,
            Token::PENDOWN => state.pen_down = true,
            Token::FORWARD(value) => {
                let length = get_expected_num_from_logo_value_or_err(state, value, token);
                let new_pos: (i32, i32);
                if state.pen_down {
                    new_pos = draw_line(state, state.angle as i32, length as i32);
                } else {
                    new_pos = pretend_draw_line(state, state.angle as i32, length as i32);
                }
                state.pen_pos[0] = new_pos.0 as f32;
                state.pen_pos[1] = new_pos.1 as f32;
            }
            Token::BACK(value) => {
                let length = get_expected_num_from_logo_value_or_err(state, value, token);
                let new_pos: (i32, i32);
                if state.pen_down {
                    new_pos = draw_line(state, 180 + state.angle as i32, length as i32);
                } else {
                    new_pos = pretend_draw_line(state, 180 + state.angle as i32, length as i32);
                }
                state.pen_pos[0] = new_pos.0 as f32;
                state.pen_pos[1] = new_pos.1 as f32;
            }
            Token::LEFT(value) => {
                let length = get_expected_num_from_logo_value_or_err(state, value, token);
                let new_pos: (i32, i32);
                if state.pen_down {
                    new_pos = draw_line(state, (state.angle - 90.0) as i32, length as i32);
                } else {
                    new_pos = pretend_draw_line(state, (state.angle - 90.0) as i32, length as i32);
                }
                state.pen_pos[0] = new_pos.0 as f32;
                state.pen_pos[1] = new_pos.1 as f32;
            }
            Token::RIGHT(value) => {
                let length = get_expected_num_from_logo_value_or_err(state, value, token);
                let new_pos: (i32, i32);
                if state.pen_down {
                    new_pos = draw_line(state, (state.angle + 90.0) as i32, length as i32);
                } else {
                    new_pos = pretend_draw_line(state, (state.angle + 90.0) as i32, length as i32);
                }
                state.pen_pos[0] = new_pos.0 as f32;
                state.pen_pos[1] = new_pos.1 as f32;
            }
            Token::SETPENCOLOR(value) => {
                state.color = get_expected_num_from_logo_value_or_err(state, value, token);
            }
            Token::TURN(value) => {
                state.angle += get_expected_num_from_logo_value_or_err(state, value, token);
            }
            Token::SETHEADING(value) => {
                state.angle = get_expected_num_from_logo_value_or_err(state, value, token);
            }
            Token::SETX(value) => {
                state.pen_pos[0] = get_expected_num_from_logo_value_or_err(state, value, token);
            }
            Token::SETY(value) => {
                state.pen_pos[1] = get_expected_num_from_logo_value_or_err(state, value, token);
            }
            Token::MAKE(var_name, value) => {
                let terminal_value = get_terminal_value_from_logo_value(&state, value);
                state.variables.insert(var_name.clone(), terminal_value);
            }
            Token::ADDASSIGN(name, value) => {
                let to_add = get_expected_num_from_logo_value_or_err(state, value, token);
                match state.variables.get_mut(name) {
                    Some(terminal_value) => match terminal_value {
                        Terminal_Value::Float(float) => *float += to_add,
                        other => panic!("cannot ADDASSIGN to variable of type {other:?}"),
                    },
                    None => panic!(
                        "Tried to addassign {value:?} to {name}, but {name} isn't in the variable map"
                    ),
                };
            }
            Token::IF(logo_value, tokens) => {
                let condition = get_expected_bool_from_logo_value_or_err(state, &logo_value, token);
                if condition {
                    execute_tokens(tokens, state);
                }
            }
            Token::WHILE(logo_value, tokens) => loop {
                let condition = get_expected_bool_from_logo_value_or_err(state, &logo_value, token);
                if !condition {
                    break;
                }
                execute_tokens(tokens, state);
            },
            Token::NOOP => {}
        }
    }
}

// Recurisve descent parse 'values'
// Index tells this function where in the line to continue parsing from.
fn parse_logo_value(tokens: &[&str], index: &mut usize) -> Logo_Value {
    if *index >= tokens.len() {
        panic!("fuuuuuck")
    }
    let token = tokens[*index];
    *index += 1; // consume this token
    let token = token.trim();

    // Check if it's an operator and therefore needs 2 operands, which may be more logo_values
    // and therefore we need to recurse. i.e. the 'recursive' case of recursive descent parsing.
    if OP_MAP.contains_key(token) {
        let op = OP_MAP[token].clone();
        let left = parse_logo_value(tokens, index);
        let right = parse_logo_value(tokens, index);
        return Logo_Value::Math_Expression(op, Box::new(left), Box::new(right));
    } else {
        if token == "\"TRUE" {
            Logo_Value::Boolean(true)
        } else if token == "\"FALSE" {
            Logo_Value::Boolean(false)
        }
        // This will parse out a number in a case wehre it shouldn't
        // like "ab243a5" => 2435, but ehhh.
        else if let Ok(num) = token
            .chars()
            .filter(|ch| ch.is_digit(10))
            .collect::<String>()
            .parse::<f32>()
        {
            return Logo_Value::Numerical(num);
        } else {
            // It's a query or variable.
            return match token {
                "XCOR" => Logo_Value::Query(Query_Type::XCOR),
                "YCOR" => Logo_Value::Query(Query_Type::YCOR),
                "COLOR" => Logo_Value::Query(Query_Type::COLOR),
                "HEADING" => Logo_Value::Query(Query_Type::HEADING),
                // Could probably check if it's valid to try to use this variable right here.
                _ => Logo_Value::Variable(token.to_string()),
            };
        }
    }
}

/*
    Gives the terminal_value from logo_value, i.e. if we need to perform math, look up in the variable map, etc
    it happens here.
*/
fn get_terminal_value_from_logo_value(
    state: &Interpreter_State,
    logo_value: &Logo_Value,
) -> Terminal_Value {
    return match logo_value {
        Logo_Value::Boolean(val) => Terminal_Value::Boolean(*val),
        Logo_Value::Numerical(num) => Terminal_Value::Float(*num),
        Logo_Value::Variable(var_name) => {
            let clean_name = var_name[1..].trim();
            match state.variables.get(clean_name) {
                Some(&terminal_value) => {
                    return terminal_value;
                }
                None => {
                    eprintln!("{:#?}", state.variables);
                    panic!("Tried to access uninitialised var - {clean_name}\n")
                }
            };
        }
        Logo_Value::Query(query) => match query {
            Query_Type::XCOR => return Terminal_Value::Float(state.pen_pos[0]),
            Query_Type::YCOR => return Terminal_Value::Float(state.pen_pos[1]),
            Query_Type::COLOR => return Terminal_Value::Float(state.color),
            Query_Type::HEADING => return Terminal_Value::Float(state.angle),
        },
        Logo_Value::Math_Expression(operator, value1, value2) => {
            let terminal_1 = get_terminal_value_from_logo_value(state, value1);
            let terminal_2 = get_terminal_value_from_logo_value(state, value2);
            match operator {
                Operator::EQ => match terminal_1 {
                    Terminal_Value::Float(float) => match terminal_2 {
                        Terminal_Value::Float(other_float) => {
                            return Terminal_Value::Boolean(float == other_float);
                        }
                        other => {
                            panic!("cannot compare {float} to {other:?}")
                        }
                    },
                    Terminal_Value::Boolean(bool) => match terminal_2 {
                        Terminal_Value::Boolean(other_bool) => {
                            return Terminal_Value::Boolean(bool == other_bool);
                        }
                        other => {
                            panic!("cannot compare {bool} to {other:?}")
                        }
                    },
                },
                Operator::NE => match terminal_1 {
                    Terminal_Value::Float(float) => match terminal_2 {
                        Terminal_Value::Float(other_float) => {
                            return Terminal_Value::Boolean(float != other_float);
                        }
                        other => {
                            panic!("cannot compare {float} to {other:?}")
                        }
                    },
                    Terminal_Value::Boolean(bool) => match terminal_2 {
                        Terminal_Value::Boolean(other_bool) => {
                            return Terminal_Value::Boolean(bool != other_bool);
                        }
                        other => {
                            panic!("cannot compare {bool} to {other:?}")
                        }
                    },
                },
                Operator::GT => match terminal_1 {
                    Terminal_Value::Float(float) => match terminal_2 {
                        Terminal_Value::Float(other_float) => {
                            return Terminal_Value::Boolean(float > other_float);
                        }
                        other => {
                            panic!("cannot compare {float} to {other:?}")
                        }
                    },
                    other => {
                        panic!("cannot use {other:?} in GT comparison")
                    }
                },
                Operator::LT => match terminal_1 {
                    Terminal_Value::Float(float) => match terminal_2 {
                        Terminal_Value::Float(other_float) => {
                            return Terminal_Value::Boolean(float < other_float);
                        }
                        other => {
                            panic!("cannot compare {float} to {other:?}")
                        }
                    },
                    other => {
                        panic!("cannot compare to {other:?}")
                    }
                },
                Operator::AND => match terminal_1 {
                    Terminal_Value::Boolean(bool) => match terminal_2 {
                        Terminal_Value::Boolean(other_bool) => {
                            return Terminal_Value::Boolean(bool && other_bool);
                        }
                        other => {
                            panic!("cannot perform AND on {other:?}")
                        }
                    },
                    other => panic!("cannot perform AND on {other:?}"),
                },
                Operator::OR => match terminal_1 {
                    Terminal_Value::Boolean(bool) => match terminal_2 {
                        Terminal_Value::Boolean(other_bool) => {
                            return Terminal_Value::Boolean(bool || other_bool);
                        }
                        other => {
                            panic!("cannot perform OR on {other:?}")
                        }
                    },
                    other => panic!("cannot perform OR on {other:?}"),
                },
                Operator::PLUS => match terminal_1 {
                    Terminal_Value::Float(float) => match terminal_2 {
                        Terminal_Value::Float(other_float) => {
                            return Terminal_Value::Float(float + other_float);
                        }
                        other => {
                            panic!("cannot perform PLUS on {other:?}")
                        }
                    },
                    other => {
                        panic!("cannot perform PLUS on {other:?}")
                    }
                },
                Operator::MINUS => match terminal_1 {
                    Terminal_Value::Float(float) => match terminal_2 {
                        Terminal_Value::Float(other_float) => {
                            return Terminal_Value::Float(float - other_float);
                        }

                        other => {
                            panic!("cannot perform MINUS on {other:?}")
                        }
                    },
                    other => {
                        panic!("cannot perform MINUS on {other:?}")
                    }
                },
                Operator::MULTIPLY => match terminal_1 {
                    Terminal_Value::Float(float) => match terminal_2 {
                        Terminal_Value::Float(other_float) => {
                            return Terminal_Value::Float(float * other_float);
                        }
                        other => {
                            panic!("cannot perform MULTIPLY on {other:?}")
                        }
                    },
                    other => {
                        panic!("cannot perform MULTIPLY on {other:?}")
                    }
                },
                Operator::DIVIDE => match terminal_1 {
                    Terminal_Value::Float(float) => match terminal_2 {
                        Terminal_Value::Float(other_float) => {
                            return Terminal_Value::Float(float / other_float);
                        }
                        other => {
                            panic!("cannot perform DIVIDE on {other:?}")
                        }
                    },
                    other => {
                        panic!("cannot perform DIVIDE on {other:?}")
                    }
                },
            }
        }
    };
}

fn get_expected_num_from_logo_value_or_err(
    state: &Interpreter_State,
    logo_value: &Logo_Value,
    token: &Token,
) -> f32 {
    match get_terminal_value_from_logo_value(state, logo_value) {
        Terminal_Value::Float(value) => value,
        other => {
            panic!("The value {other:?} is not a valid value for operation {token:#?}")
        }
    }
}

fn get_expected_bool_from_logo_value_or_err(
    state: &Interpreter_State,
    logo_value: &Logo_Value,
    token: &Token,
) -> bool {
    match get_terminal_value_from_logo_value(state, logo_value) {
        Terminal_Value::Boolean(value) => value,
        other => panic!("The value {other:?} is not a valid value for operation {token:#?}"),
    }
}

/*
    Draws line and returns new position of the pen.
*/
fn draw_line(state: &mut Interpreter_State, angle: i32, length: i32) -> (i32, i32) {
    match state.image.draw_simple_line(
        state.pen_pos[0] as i32,
        state.pen_pos[1] as i32,
        angle,
        length,
        COLORS[state.color as usize],
    ) {
        Ok((new_x, new_y)) => {
            return (new_x, new_y);
        }
        Err(e) => {
            panic!("{e}");
        }
    }
}

/*
    Like draw line, but it doesn't actually draw the line, instead returns where the end up
    if you were to draw the line.
*/
fn pretend_draw_line(state: &mut Interpreter_State, angle: i32, length: i32) -> (i32, i32) {
    return get_end_coordinates(
        state.pen_pos[0] as i32,
        state.pen_pos[1] as i32,
        angle,
        length,
    );
}
