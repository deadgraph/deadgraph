import { Injectable } from '@nestjs/common';

// A control: an ordinary provider that nothing injects must still be reported.
@Injectable()
export class PlainDead {}
