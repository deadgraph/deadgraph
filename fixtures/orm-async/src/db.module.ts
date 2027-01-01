import { TypeOrmModule } from '@nestjs/typeorm';

// Both factory forms name files through the returned object: an arrow with an expression
// body, and a method with a block body.
export const DbModule = [
  TypeOrmModule.forRootAsync({
    useFactory: () => ({ type: 'sqlite', entities: ['src/items/*.entity.ts'] }),
  }),
  TypeOrmModule.forRootAsync({
    inject: [],
    useFactory() {
      return { type: 'sqlite', migrations: ['src/migrations/*.ts'] };
    },
  }),
];
