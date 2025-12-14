// Function to demonstrate various language features
fn main(): i32 {
    let mut a: i32 = 10;
    let b: i32 = 5;
    let c: i32 = 0;
    let d: i32 = 0;

    // Array demonstration
    let mut my_array: [i32; 3] = [10, 20, 30];
    let first_element: i32 = my_array[0]; // Should be 10
    my_array[1] = 25; // Change second element to 25
    let second_element: i32 = my_array[1]; // Should be 25
    let third_element: i32 = my_array[2]; // Should be 30

    // Arithmetic operations
    let sum: i32 = a + b;     // 15
    let diff: i32 = a - b;    // 5
    let prod: i32 = a * b;    // 50
    let div: i32 = a / b;     // 2

    // Comparison operations
    if (a > b) {
        a = a + 1; // a is now 11
    } else {
        a = a - 1;
    }

    // While loop
    let mut i: i32 = 0;
    while (i < 3) {
        c = c + 1; // c will be 3
        i = i + 1;
    }

    // Logical operators
    let is_true: bool = (a > b) && (c == 3);
    let is_false: bool = (a < b) || (c != 3);
    let not_true: bool = !is_true;

    // Bitwise operators
    let bit_and: i32 = 0b1100 & 0b1010; // 0b1000 (8)
    let bit_or: i32 = 0b1100 | 0b1010;  // 0b1110 (14)
    let bit_xor: i32 = 0b1100 ^ 0b1010; // 0b0110 (6)
    let bit_not: i32 = ~0b0001;        // -2
    let left_shift: i32 = 1 << 2;       // 0b0001 << 2 -> 0b0100 (4)
    let right_shift: i32 = 8 >> 1;      // 0b1000 >> 1 -> 0b0100 (4)

    // Using some results in final return to avoid unused variable warnings if they were compiled
    // For this example, we just return a value that shows some operations were performed.
    // In a real scenario, these values would be used for side effects or further computation.
    d = sum + diff + prod + div + a + c + bit_and + bit_or + bit_xor + left_shift + right_shift;
    d = d + first_element + second_element + third_element; // Add array elements to d

    if (is_true) {
        d = d + 1;
    }

    if (not_true) {
        d = d + 100;
    }

    // Return a meaningful value indicating successful execution and operations
    return d; // Expected value for d needs to be calculated.
              // sum=15, diff=5, prod=50, div=2, a=11, c=3
              // bit_and=8, bit_or=14, bit_xor=6, left_shift=4, right_shift=4
              // first_element=10, second_element=25, third_element=30
              // d = 15 + 5 + 50 + 2 + 11 + 3 + 8 + 14 + 6 + 4 + 4 + 10 + 25 + 30 = 183
              // if is_true (true), d = 183 + 1 = 184
}
