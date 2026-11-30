use compiler_macro::compute;

fn main() {
    let outputs = compute! {
        let a = 2 + 3;
        let b = a * 4;
        print(b);
        print((b + 1) * 2);
    };

    println!("{outputs:?}");
}
