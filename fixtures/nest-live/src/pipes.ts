import { Injectable } from '@nestjs/common';

// Used through @UseInterceptors, @UsePipes and @UseFilters on AppController.index.
@Injectable()
export class CacheInterceptor {}

@Injectable()
export class TrimPipe {}

@Injectable()
export class ErrorFilter {}

// Global: registered with APP_PIPE and APP_FILTER, never named in a decorator.
@Injectable()
export class GlobalPipe {}

@Injectable()
export class GlobalFilter {}
