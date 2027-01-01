import { TypeOrmModule } from '@nestjs/typeorm';

// forRoot with a fixed glob: src/models/*.entity.ts is loaded.
export const dbModule = TypeOrmModule.forRoot({
  type: 'sqlite',
  entities: ['src/models/*.entity.ts'],
});
