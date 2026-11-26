// Toy Ops — TableGen operation definitions.

#ifndef TOY_OPS_TD
#define TOY_OPS_TD

include "mlir/IR/OpBase.td"
include "mlir/Interfaces/SideEffectInterfaces.td"
include "Toy/ToyDialect.td"

class Toy_Op<string mnemonic, list<Trait> traits = []>
    : Op<Toy_Dialect, mnemonic, traits>;

def Toy_PrintOp : Toy_Op<"print"> {
  let summary = "Print a tensor value (dialect demo)";
  let arguments = (ins AnyType:$input);
  let assemblyFormat = "$input attr-dict `:` type($input)";
}

#endif // TOY_OPS_TD
