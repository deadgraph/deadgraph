import { Controller, Get } from '@nestjs/common';
import { LibService } from './lib.service';

@Controller('lib')
export class LibController {
  constructor(private readonly svc: LibService) {}

  @Get()
  index(): string {
    return 'ok';
  }
}
