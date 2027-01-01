import { Injectable } from '@nestjs/common';

// Registered in AppModule but nothing injects it.
@Injectable()
export class DeadService {}

// Injected only by ChainStart, which is itself dead.
@Injectable()
export class ChainEnd {}

@Injectable()
export class ChainStart {
  constructor(private readonly end: ChainEnd) {}
}

// Its token 'UNUSED_TOKEN' is never injected.
@Injectable()
export class UnusedImpl {}

// Injected only by the factory for 'DEAD_FACTORY', which nothing injects.
@Injectable()
export class FactoryOnlyDead {}
