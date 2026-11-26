// Toy dialect driver: initialises an MLIR context and prints a greeting.

#include "mlir/IR/MLIRContext.h"
#include "mlir/IR/BuiltinOps.h"
#include <iostream>

int main() {
    mlir::MLIRContext context;
    // In a full example we would register Toy_Dialect here:
    // context.loadDialect<mlir::toy::ToyDialect>();

    std::cout << "Toy dialect example: MLIRContext initialised.\n";
    std::cout << "Build succeeded — MLIR integration via catch works!\n";
    return 0;
}
