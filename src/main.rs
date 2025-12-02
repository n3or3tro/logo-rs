#![allow(non_camel_case_types)]
use core::{fmt, panic};
use phf::phf_map;
use std::{
    collections::HashMap,
    env::{self},
    fs,
};
use unsvg::{COLORS, Image, get_end_coordinates};

#[derive(Debug, Copy, Clone)]
struct Var_Entry {
    value: Terminal_Value,
    // The idea is during tokenization, we will store any variable we
    // come across but it will be .ready = false. Then when we parse the tokens
    // if we find that variable name, we will set it to .read = true. If a line of
    // code tries to access it when .ready = false, it errors out, if it's ready,
    // we just return it like normal.
    ready: bool,
}

// struct Procedure_State {
//     argument_names: Vec<String>,
//     statements: Vec<Token>,
// }

struct Interpreter_State {
    pen_pos: [f32; 2],
    pen_down: bool,
    color: f32,
    angle: f32,
    image: Image,
    variables: HashMap<String, Var_Entry>,
    // procedures: HashMap<String, Procedure_State>,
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

// Ultimately when evaluation higher level expressions, you only ever end up
// with bool or f32.
#[derive(Debug, Copy, Clone)]
enum Terminal_Value {
    Float(f32),
    Boolean(bool),
    // Used when we parse a variable, we have to put an entry in the variable map, but it's
    // value is undefined until that MAKE statement actually runs.
    Undefined,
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
    // PROC(String, Vec<String>, Vec<Token>),     // (proc name, argument names, statements)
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
        variables: HashMap::<String, Var_Entry>::new(),
        // procedures: HashMap::<String, Procedure_State>::new(),
    };

    let tokens = parse_out_tokens(&mut state, file_contents.as_str());
    println!("tokens after parsing");
    for token in &tokens {
        println!("{:?}", token)
    }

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

fn parse_out_token(state: &mut Interpreter_State, line: &str) -> Token {
    let line_tokens: Vec<&str> = line.split(" ").collect();
    let token = line_tokens[0].trim();
    return match token {
        // "TO" => {
        //     let fn_name = match line_as_text_tokens.get(1) {
        //         Some(name) => name,
        //         None => panic!("Didn't provide function name"),
        //     };
        //     let mut fn_args = vec![];
        //     for arg in line_as_text_tokens[2..].iter() {
        //         fn_args.push(arg.to_string());
        //     }

        //     let mut fn_statements = vec![];
        //     *curr_index += 1;
        //     while *curr_index < lines.len() {
        //         let next_line = lines[*curr_index];
        //         if next_line == "END" {
        //             break;
        //         }
        //         fn_statements.push(parse_out_token(state, lines, curr_index));
        //     }
        //     Token::PROC(fn_name.to_string(), fn_args, fn_statements)
        // }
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

            println!(
                "Insertin variable {} with value {:?} into the map",
                var_name, value
            );

            state.variables.insert(
                var_name.to_string(),
                Var_Entry {
                    value: Terminal_Value::Undefined,
                    ready: false,
                },
            );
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
                .strip_prefix(":")
                .unwrap()
                .to_string();
            Token::ADDASSIGN(var_name, value)
        }
        _ => {
            println!("Don't know how to convert string '{token}' into a token");
            Token::NOOP
        }
    };
}

fn parse_out_tokens(state: &mut Interpreter_State, file_contents: &str) -> Vec<Token> {
    let mut tokens = Vec::<Token>::new();
    let lines: Vec<&str> = file_contents.split("\n").collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        // Skip comments.
        if line.starts_with("//") || line.len() == 0 {
            i += 1;
            continue;
        }
        let token = parse_out_token(state, line);
        let new_token: Token = match token {
            Token::IF(logo_value, mut commands) => {
                for (j, next) in lines[i + 1..].into_iter().enumerate() {
                    let next_line = next.trim();
                    if next_line == "]" {
                        i += 1;
                        break;
                    }
                    // Aka we reached the end of the file
                    if j + i == lines.len() - 1 {
                        panic!(
                            "Reached the end of the file without finding the closing ']' the IF statement"
                        )
                    }

                    if next_line.len() == 0 {
                        continue;
                    }

                    i += 1;
                    let next_token = parse_out_token(state, next_line);
                    commands.push(next_token);
                }
                Token::IF(logo_value, commands)
            }
            Token::WHILE(logo_value, mut commands) => {
                for (j, next) in lines[i + 1..].into_iter().enumerate() {
                    let next_line = next.trim();
                    if next_line == "]" {
                        i += 1;
                        break;
                    }

                    // Aka we reached the end of the file
                    if j + i == lines.len() - 1 {
                        panic!(
                            "Reached the end of the file without finding the closing ']' the IF statement"
                        )
                    }

                    if next_line.len() == 0 {
                        continue;
                    }

                    println!("adding {next_line} to code for this while statement");
                    i += 1;
                    let next_token = parse_out_token(state, next_line);
                    commands.push(next_token);
                }
                Token::WHILE(logo_value, commands)
            }
            other => other,
        };
        tokens.push(new_token);
        i += 1;
    }
    return tokens;
}

fn execute_tokens(tokens: &Vec<Token>, state: &mut Interpreter_State) {
    for token in tokens {
        println!("executing {token:?}");
        match token {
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
                let new_value = get_terminal_value_from_logo_value(&state, value);
                match state.variables.get_mut(var_name) {
                    Some(var_state) => {
                        var_state.ready = true;
                        var_state.value = new_value;
                        println!("set '{var_name}' variable as ready to be accessed");
                    }
                    None => panic!("Tried to access variable {var_name} before it was assigned!"),
                }
            }
            Token::ADDASSIGN(name, value) => {
                println!("add assign {value:?} to {name}");
                let to_add = get_expected_num_from_logo_value_or_err(state, value, token);
                match state.variables.get_mut(name) {
                    Some(var_state) => match var_state.value {
                        Terminal_Value::Float(value) => {
                            var_state.value = Terminal_Value::Float(value + to_add)
                        }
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
                println!("condition inside while loop is: {condition}");
                println!("was computed from evaluating: {logo_value:?}");
                if !condition {
                    break;
                }
                println!("executing tokens: {tokens:?}\n");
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
        // This will probably parse out a number in a case wehre it shouldn't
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
                Some(&var_entry) => {
                    if var_entry.ready {
                        return var_entry.value;
                    } else {
                        panic!(
                            "{clean_name} is declared later in the program\nvariable map: {:#?}",
                            state.variables
                        );
                    }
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
                    other => {
                        panic!("cannot compare to {other:?}")
                    }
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
                    other => {
                        panic!("cannot compare  to {other:?}")
                    }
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
