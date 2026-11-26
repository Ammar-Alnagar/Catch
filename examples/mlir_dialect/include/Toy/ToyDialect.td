// Toy Dialect — TableGen definition
// Minimal dialect skeleton for catch MLIR example.

#ifndef TOY_DIALECT_TD
#define TOY_DIALECT_TD

include "mlir/IR/DialectBase.td"

def Toy_Dialect : Dialect {
  let name = "toy";
  let summary = "A minimal Toy dialect for catch examples";
  let description = [{
    The Toy dialect is a teaching example for the catch MLIR template.
  }];
  let cppNamespace = "::mlir::toy";
}

#endif // TOY_DIALECT_TD
