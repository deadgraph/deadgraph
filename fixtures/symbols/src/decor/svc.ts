import { Log } from './log';
import { Dep } from './dep';

// Dep is used at runtime as a constructor parameter type (emitDecoratorMetadata).
@Log
export class Svc {
  constructor(private readonly dep: Dep) {}
}
