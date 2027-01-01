import { Module } from '@nestjs/common';
import { APP_GUARD, APP_INTERCEPTOR } from '@nestjs/core';
import { AppController } from './app.controller';
import { ByTypeService } from './by-type.service';
import { FactoryDep } from './factory-dep';
import { AliasTarget, ImplClass } from './impl';
import { LifecycleService } from './lifecycle.service';
import { CronService, EventListener, QueueConsumer } from './jobs';
import { AuthGuard, LogInterceptor, RolesGuard } from './guards';
import { EventsGateway } from './gateway';
import { LookedUpService } from './lookup.service';
import { WeirdService } from './weird.service';
import { ChainEnd, ChainStart, DeadService, FactoryOnlyDead, UnusedImpl } from './dead';
import { ALIAS_TOKEN, CONFIG, DB_CLIENT } from './tokens';
import { SharedModule } from './shared/shared.module';
import { GlobalModule } from './global/global.module';
import { RootModule } from './root/root.module';
import { ForRootDead } from './root/for-root-dead';
import { DynamicModule } from './dynamic/dynamic.module';
import { GlobalFilter, GlobalPipe } from './pipes';
import { CacheInterceptor, ErrorFilter, TrimPipe } from './pipes';
import { APP_FILTER as FILTER_TOKEN, APP_PIPE } from '@nestjs/core';
import { IntervalJob, TimeoutJob, MessageHandler, EventHandler, UserResolver, CreateHandler, FindHandler, SavedHandler } from './handlers';

@Module({
  imports: [
    SharedModule,
    GlobalModule,
    RootModule.forRoot({ providers: [ForRootDead] }),
    DynamicModule,
  ],
  controllers: [AppController],
  providers: [
    ByTypeService,
    FactoryDep,
    { provide: CONFIG, useValue: { name: 'x' } },
    { provide: 'LITERAL', useValue: 1 },
    { provide: DB_CLIENT, useFactory: (dep: FactoryDep) => dep, inject: [FactoryDep] },
    { provide: 'IMPL_TOKEN', useClass: ImplClass },
    { provide: ALIAS_TOKEN, useExisting: AliasTarget },
    AliasTarget,
    LifecycleService,
    CronService,
    EventListener,
    QueueConsumer,
    AuthGuard,
    { provide: APP_GUARD, useClass: RolesGuard },
    { provide: APP_INTERCEPTOR, useClass: LogInterceptor },
    LookedUpService,
    WeirdService,
    EventsGateway,
    { provide: 'UNUSED_TOKEN', useClass: UnusedImpl },
    { provide: 'DEAD_FACTORY', useFactory: (d: FactoryOnlyDead) => d, inject: [FactoryOnlyDead] },
    ChainStart,
    ChainEnd,
    FactoryOnlyDead,
    DeadService,
    CacheInterceptor,
    TrimPipe,
    ErrorFilter,
    { provide: APP_PIPE, useClass: GlobalPipe },
    { provide: FILTER_TOKEN, useClass: GlobalFilter },
    IntervalJob,
    TimeoutJob,
    MessageHandler,
    EventHandler,
    UserResolver,
    CreateHandler,
    FindHandler,
    SavedHandler,
  ],
})
export class AppModule {}
