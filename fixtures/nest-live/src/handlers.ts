import { Injectable } from '@nestjs/common';
import { Interval, Timeout } from '@nestjs/schedule';
import { EventPattern, MessagePattern } from '@nestjs/microservices';
import { CommandHandler, EventsHandler, QueryHandler } from '@nestjs/cqrs';
import { Resolver } from '@nestjs/graphql';

// Each class has one framework decorator, and each one makes the class alive on its own.
@Injectable()
export class IntervalJob {
  @Interval(1000)
  tick(): void {}
}

@Injectable()
export class TimeoutJob {
  @Timeout(500)
  once(): void {}
}

@Injectable()
export class MessageHandler {
  @MessagePattern('get')
  get(): string {
    return 'ok';
  }
}

@Injectable()
export class EventHandler {
  @EventPattern('created')
  created(): void {}
}

@Resolver()
export class UserResolver {}

@CommandHandler(class {})
export class CreateHandler {}

@QueryHandler(class {})
export class FindHandler {}

@EventsHandler(class {})
export class SavedHandler {}
