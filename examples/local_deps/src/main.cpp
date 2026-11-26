#include "vecmath.hpp"
#include <iostream>

int main() {
    vecmath::Vec3 a{1.0f, 2.0f, 3.0f};
    vecmath::Vec3 b{4.0f, 5.0f, 6.0f};
    std::cout << "Dot product: " << vecmath::dot(a, b) << "\n";
    return 0;
}
