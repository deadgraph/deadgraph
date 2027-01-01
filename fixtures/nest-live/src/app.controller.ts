import { Controller, Get, Inject, UseFilters, UseGuards, UseInterceptors, UsePipes } from '@nestjs/common';
import { CacheInterceptor, ErrorFilter, TrimPipe } from './pipes';
import { ModuleRef } from '@nestjs/core';
import { ByTypeService } from './by-type.service';
import { ALIAS_TOKEN, CONFIG, DB_CLIENT } from './tokens';
import { SharedService } from './shared/shared.service';
import { AuthGuard } from './guards';
import { LookedUpService } from './lookup.service';

@Controller('app')
export class AppController {
  @Inject(DB_CLIENT) private readonly db!: unknown;

  constructor(
    private readonly byType: ByTypeService,
    @Inject(CONFIG) private readonly config: unknown,
    @Inject('LITERAL') private readonly literal: unknown,
    @Inject('IMPL_TOKEN') private readonly impl: unknown,
    @Inject(ALIAS_TOKEN) private readonly alias: unknown,
    private readonly shared: SharedService,
    private readonly moduleRef: ModuleRef,
  ) {}

  @Get()
  @UseGuards(AuthGuard)
  @UseInterceptors(CacheInterceptor)
  @UsePipes(TrimPipe)
  @UseFilters(ErrorFilter)
  index(): string {
    return String(this.moduleRef.get(LookedUpService, { strict: false }) ?? '');
  }
}
