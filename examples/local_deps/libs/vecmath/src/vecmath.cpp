#include "vecmath.hpp"

namespace vecmath {
float dot(const Vec3& a, const Vec3& b) {
    return a.x * b.x + a.y * b.y + a.z * b.z;
}
} // namespace vecmath
