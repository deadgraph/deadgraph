import { Injectable } from '@nestjs/common';
import { CustomThing } from './decorators';

@Injectable()
export class WeirdService {
  @CustomThing()
  run(): void {}
}
