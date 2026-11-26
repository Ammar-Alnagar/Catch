#include <cassert>

int square(int x) {
    return x * x;
}

int main() {
    assert(square(5) == 25);
    assert(square(-3) == 9);
    return 0;
}
