<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import AuthCard from '@/components/auth/AuthCard.vue';
import AuthHeader from '@/components/auth/AuthHeader.vue';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { PasswordInput } from '@/components/ui/password-input';
</script>

<template>
    <main class="min-h-dvh bg-muted/30 px-4 text-foreground">
        <AuthCard>
            <AuthHeader title="Create Account" subtitle="Register to start designing your custom products" />

            <Form
                v-slot="{ errors, processing }"
                action="/register"
                method="post"
                :reset-on-error="['password', 'password_confirmation']"
                class="space-y-6"
            >
                <div class="flex flex-col gap-2">
                    <Label for="name">Name</Label>
                    <Input
                        id="name"
                        name="name"
                        type="text"
                        required
                        maxlength="255"
                        autocomplete="name"
                        :aria-invalid="errors.name ? true : undefined"
                    />
                    <p v-if="errors.name" class="text-sm text-destructive">{{ errors.name }}</p>
                </div>

                <div class="flex flex-col gap-2">
                    <Label for="email">Email</Label>
                    <Input
                        id="email"
                        name="email"
                        type="email"
                        placeholder="your@email.com"
                        required
                        autocomplete="email"
                        :aria-invalid="errors.email ? true : undefined"
                    />
                    <p v-if="errors.email" class="text-sm text-destructive">{{ errors.email }}</p>
                </div>

                <div class="flex flex-col gap-2">
                    <Label for="password">Password</Label>
                    <PasswordInput id="password" name="password" minlength="8" required autocomplete="new-password" />
                    <p v-if="errors.password" class="text-sm text-destructive">{{ errors.password }}</p>
                </div>

                <div class="flex flex-col gap-2">
                    <Label for="password_confirmation">Confirm Password</Label>
                    <PasswordInput
                        id="password_confirmation"
                        name="password_confirmation"
                        required
                        autocomplete="new-password"
                    />
                </div>

                <Button type="submit" size="lg" class="w-full" :disabled="processing">
                    {{ processing ? 'Registering...' : 'Register' }}
                </Button>

                <p class="text-center text-sm leading-6 text-muted-foreground sm:text-base">
                    Already have an account?
                    <Link href="/login" class="text-primary hover:text-primary-hover hover:underline">Log in</Link>
                </p>
            </Form>
        </AuthCard>
    </main>
</template>
