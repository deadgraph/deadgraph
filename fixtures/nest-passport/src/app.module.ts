import { Module } from '@nestjs/common';
import { JwtStrategy } from './jwt.strategy';
import { PlainDead } from './plain';

@Module({ providers: [JwtStrategy, PlainDead] })
export class AppModule {}
